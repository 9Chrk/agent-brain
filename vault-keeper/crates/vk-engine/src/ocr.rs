//! Outils locaux optionnels de l'étape `Convert` (`Converted::NeedsTool`) : OCR et transcription.
//!
//! Un PDF scanné n'est **jamais** passé brut à tesseract : on le rasterise page par page
//! (`vk_ingest::pdf::PdfRaster`, en mémoire, depuis l'artefact `raw`) puis chaque image est
//! OCRisée par `vk-agents`. Bornes (pages, échéance, délai par page) : `vk_ingest::pdf::limits`.

use crate::*;
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};
use vk_ingest::pdf::{limits, PdfRaster};
use vk_ingest::{Doc, FileKind};
use vk_types::provider::CancelToken;

/// Intervalle de scrutation de l'annulation / échéance pendant la rasterisation d'une page.
const RENDER_POLL_MS: u64 = 25;

/// Résultat de l'OCR d'un PDF : texte paginé + métadonnées.
pub(crate) struct PdfOcr {
    pub text: String,
    pub meta: Vec<(String, String)>,
}

/// Résultat de l'OCR d'une page individuelle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PageOcr {
    /// Texte extrait (non vide après `trim()`).
    Text(String),
    /// Page blanche / aucun texte reconnu sans erreur.
    Empty,
    /// Échec de rendu ou d'OCR (message tronqué).
    Failed(String),
}

/// Résultat de l'OCR sélectif d'un sous-ensemble de pages d'un PDF (VK-29 / VK-30).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedPagesOcr {
    /// `(index_0_based, résultat)` pour chaque page effectivement traitée.
    pub pages: Vec<(usize, PageOcr)>,
    /// Nombre de pages demandées.
    pub requested: usize,
    /// Nombre de pages effectivement traitées (rendu + OCR tentés avant coupure).
    pub processed: usize,
    /// Nombre de pages ayant produit du texte non vide.
    pub with_text: usize,
    /// `true` si la boucle s'est arrêtée avant d'avoir traité toutes les pages demandées.
    pub truncated: bool,
    /// `true` si l'arrêt anticipé est dû à l'expiration de `deadline` (sinon limite `OCR_MAX_PAGES`).
    pub stopped_by_time: bool,
    /// Première erreur rencontrée (message tronqué), le cas échéant.
    pub first_err: Option<String>,
}

/// Tronque un message d'erreur technique pour l'afficher à l'utilisateur.
fn court(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect()
}

/// Boucle générique rasterisation + OCR sur un sous-ensemble de pages.
///
/// La rasterisation tourne dans un thread dédié scruté contre `cancel` et `deadline` afin
/// qu'une page lourde ne bloque jamais l'annulation ni l'échéance. Après le rendu, `cancel`
/// et le délai restant sont recalculés avant d'appeler `ocr`.
pub(crate) fn ocr_pages_with_renderer<R, O>(
    pages: &[usize],
    cancel: &CancelToken,
    deadline: Duration,
    mut renderer: R,
    mut ocr: O,
) -> VkResult<SelectedPagesOcr>
where
    R: FnMut(usize, f32) -> VkResult<Vec<u8>> + Send + 'static,
    O: FnMut(&[u8], Duration) -> VkResult<String>,
{
    if cancel.is_cancelled() {
        return Err(VkError::Cancelled);
    }
    let requested = pages.len();
    let limit = requested.min(limits::OCR_MAX_PAGES);
    if limit == 0 {
        return Ok(SelectedPagesOcr {
            pages: Vec::new(),
            requested,
            processed: 0,
            with_text: 0,
            truncated: false,
            stopped_by_time: false,
            first_err: None,
        });
    }
    if deadline.is_zero() {
        return Ok(SelectedPagesOcr {
            pages: Vec::new(),
            requested,
            processed: 0,
            with_text: 0,
            truncated: true,
            stopped_by_time: true,
            first_err: None,
        });
    }

    let started = Instant::now();
    let mut out_pages = Vec::with_capacity(limit);
    let (mut with_text, mut processed) = (0usize, 0usize);
    let mut first_err: Option<String> = None;
    let mut stopped_by_time = false;

    let (req_tx, req_rx) = mpsc::channel::<usize>();
    let (res_tx, res_rx) = mpsc::channel::<VkResult<Vec<u8>>>();
    std::thread::spawn(move || {
        while let Ok(idx) = req_rx.recv() {
            let res = renderer(idx, limits::OCR_SCALE);
            if res_tx.send(res).is_err() {
                break;
            }
        }
    });

    for &idx in &pages[..limit] {
        if cancel.is_cancelled() {
            return Err(VkError::Cancelled);
        }
        let left = deadline.saturating_sub(started.elapsed());
        if left.is_zero() {
            stopped_by_time = true;
            break;
        }
        if req_tx.send(idx).is_err() {
            let msg = "thread de rendu interrompu".to_string();
            first_err.get_or_insert_with(|| msg.clone());
            processed += 1;
            out_pages.push((idx, PageOcr::Failed(msg)));
            break;
        }
        let render_res = loop {
            if cancel.is_cancelled() {
                return Err(VkError::Cancelled);
            }
            let rem = deadline.saturating_sub(started.elapsed());
            if rem.is_zero() {
                stopped_by_time = true;
                break None;
            }
            let wait = rem.min(Duration::from_millis(RENDER_POLL_MS));
            match res_rx.recv_timeout(wait) {
                Ok(r) => break Some(r),
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    break Some(Err(VkError::Other("rendu interrompu".into())));
                }
            }
        };
        let Some(render_res) = render_res else {
            break;
        };
        // VK-30 : revérifier l'annulation et recalculer le temps restant APRÈS la rasterisation.
        if cancel.is_cancelled() {
            return Err(VkError::Cancelled);
        }
        let left_after_render = deadline.saturating_sub(started.elapsed());
        if left_after_render.is_zero() {
            stopped_by_time = true;
            break;
        }
        processed += 1;
        let res = render_res.and_then(|png| ocr(&png, limits::OCR_PAGE_TIMEOUT.min(left_after_render)));
        match res {
            Ok(t) if !t.trim().is_empty() => {
                with_text += 1;
                out_pages.push((idx, PageOcr::Text(t.trim().to_string())));
            }
            Ok(_) => {
                out_pages.push((idx, PageOcr::Empty));
            }
            Err(VkError::Cancelled) => return Err(VkError::Cancelled),
            Err(e) => {
                let msg = court(&e.to_string());
                first_err.get_or_insert_with(|| msg.clone());
                out_pages.push((idx, PageOcr::Failed(msg)));
            }
        }
    }

    let truncated = processed < requested;
    Ok(SelectedPagesOcr { pages: out_pages, requested, processed, with_text, truncated, stopped_by_time, first_err })
}

/// Exécute l'OCR uniquement sur les pages demandées (`pages`, indices 0-based) d'un PDF (VK-29).
/// Permet de fusionner texte numérique et pages scannées sur les PDF mixtes.
pub fn ocr_pdf_selected_pages(
    raster: Arc<PdfRaster>,
    pages: &[usize],
    cancel: &CancelToken,
    deadline: Duration,
    ocr: impl FnMut(&[u8], Duration) -> VkResult<String>,
) -> VkResult<SelectedPagesOcr> {
    ocr_pages_with_renderer(pages, cancel, deadline, move |idx, scale| raster.render_png(idx, scale), ocr)
}

/// Formate un résultat d'OCR complet en [`PdfOcr`] (texte paginé + métadonnées).
pub(crate) fn format_pdf_ocr(total: usize, sel: SelectedPagesOcr) -> VkResult<PdfOcr> {
    if sel.with_text == 0 {
        let why = sel.first_err.map(|e| format!(" (première erreur : {e})")).unwrap_or_else(|| " (pages sans texte reconnu)".into());
        return Err(VkError::Other(format!("OCR : aucune page n'a donné de texte{why}")));
    }
    let mut out = String::new();
    for (idx, res) in sel.pages {
        let page = idx + 1;
        match res {
            PageOcr::Text(t) => out.push_str(&format!("[page {page}]\n{t}\n\n")),
            PageOcr::Empty => {}
            PageOcr::Failed(_) => out.push_str(&format!("[page {page} : OCR impossible]\n\n")),
        }
    }
    let mut meta = vec![("outil".into(), "ocr".into()), ("pages_ocr".into(), format!("{}/{total}", sel.with_text))];
    if sel.truncated || sel.processed < total {
        let raison = if sel.stopped_by_time { "échéance dépassée" } else { "limite de pages" };
        meta.push(("ocr_tronque".into(), format!("{} page(s) sur {total} traitée(s) ({raison})", sel.processed)));
    }
    Ok(PdfOcr { text: out.trim_end().to_string(), meta })
}

/// Boucle OCR sur toutes les pages d'un PDF. `ocr(png, délai_max)` est injectable (tests sans tesseract).
pub(crate) fn ocr_pdf_pages(
    raster: Arc<PdfRaster>,
    cancel: &CancelToken,
    deadline: Duration,
    ocr: impl FnMut(&[u8], Duration) -> VkResult<String>,
) -> VkResult<PdfOcr> {
    let total = raster.page_count();
    let all: Vec<usize> = (0..total).collect();
    let sel = ocr_pdf_selected_pages(raster, &all, cancel, deadline, ocr)?;
    format_pdf_ocr(total, sel)
}

impl Engine {
    /// Exécute l'outil demandé par un convertisseur. `Ok(Err(message))` = outil absent : job `Skipped`.
    pub(crate) fn run_needed_tool(&self, job: &Job, tool: &str, raw: &[u8]) -> VkResult<Result<Doc, String>> {
        let id = job.id.clone();
        let cancel = self.cancel_token_for_tools(&id);
        let lang = self.profile().app.language.clone();
        let title = vk_ingest::title_from_name(&job.source.name);
        if tool == "ocr" {
            if vk_agents::which("tesseract").is_none() {
                return Ok(Err(vk_agents::tools::OCR_MISSING.into()));
            }
            let kind = self.queue.get_json::<FileKind>(&id, "kind")?.unwrap_or_else(|| vk_ingest::detect(&job.source.name, raw));
            if kind == FileKind::Pdf {
                let raster = Arc::new(PdfRaster::open(raw).map_err(|e| VkError::Other(format!("{} : {e}", job.source.name)))?);
                let o = ocr_pdf_pages(raster, &cancel, limits::OCR_DEADLINE, |png, t| vk_agents::tools::ocr_image(png, &lang, t, &cancel))
                    .map_err(|e| match e {
                        VkError::Cancelled => VkError::Cancelled,
                        other => VkError::Other(format!("{} : {other}", job.source.name)),
                    })?;
                return Ok(Ok(Doc { title, text: o.text, meta: o.meta }));
            }
            let text = vk_agents::tools::ocr_image(raw, &lang, Duration::from_secs(300), &cancel).map_err(|e| match e {
                VkError::Cancelled => VkError::Cancelled,
                other => VkError::Other(format!("{} : {}", job.source.name, court(&other.to_string()))),
            })?;
            return Ok(Ok(Doc { title, text, meta: vec![("outil".into(), "ocr".into())] }));
        }
        if tool != "transcribe" {
            return Err(VkError::Other(format!("outil inconnu : {tool}")));
        }
        if vk_agents::which("whisper-cli").is_none() {
            return Ok(Err(vk_agents::tools::WHISPER_MISSING.into()));
        }
        // Transcrire les mêmes octets que ceux dont le job enregistre l'empreinte.
        let whisper_model = self.profile().app.whisper_model.clone();
        match vk_agents::tools::transcribe_bytes(raw, &job.source.name, &lang, whisper_model.as_deref(), &cancel) {
            Ok(text) => Ok(Ok(Doc { title, text, meta: vec![("outil".into(), tool.into())] })),
            Err(VkError::Other(message)) if message == vk_agents::tools::WHISPER_MISSING => Ok(Err(message)),
            Err(e) => Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn scan() -> Arc<PdfRaster> {
        let b = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../vk-ingest/tests/fixtures/pdf/scanne.pdf")).unwrap();
        Arc::new(PdfRaster::open(&b).unwrap())
    }

    #[test]
    fn pages_ocr_concatenees_avec_separateur() {
        let mut n = 0;
        let o = ocr_pdf_pages(scan(), &CancelToken::new(), Duration::from_secs(60), |png, _| {
            assert_eq!(&png[..4], b"\x89PNG"); // jamais un PDF brut
            n += 1;
            Ok(format!("texte {n}"))
        })
        .unwrap();
        assert_eq!(o.text, "[page 1]\ntexte 1\n\n[page 2]\ntexte 2");
        assert!(o.meta.contains(&("pages_ocr".into(), "2/2".into())));
        assert!(!o.meta.iter().any(|(k, _)| k == "ocr_tronque"));
    }

    #[test]
    fn page_en_echec_notee_sans_faire_echouer_le_document() {
        let mut n = 0;
        let o = ocr_pdf_pages(scan(), &CancelToken::new(), Duration::from_secs(60), |_, _| {
            n += 1;
            if n == 1 {
                Err(VkError::Other("Leptonica Error in pixRead".into()))
            } else {
                Ok("deux".into())
            }
        })
        .unwrap();
        assert!(o.text.starts_with("[page 1 : OCR impossible]"), "{}", o.text);
        assert!(o.text.contains("[page 2]\ndeux"));
        assert!(o.meta.contains(&("pages_ocr".into(), "1/2".into())));
    }

    #[test]
    fn aucune_page_lisible_donne_une_erreur_claire() {
        let e = ocr_pdf_pages(scan(), &CancelToken::new(), Duration::from_secs(60), |_, _| Err(VkError::Other("boum".into())))
            .err()
            .unwrap()
            .to_string();
        assert!(e.contains("aucune page n'a donné de texte") && e.contains("boum"), "{e}");
    }

    #[test]
    fn annulation_entre_les_pages_et_echeance() {
        let c = CancelToken::new();
        c.cancel();
        assert!(matches!(ocr_pdf_pages(scan(), &c, Duration::from_secs(60), |_, _| Ok("x".into())), Err(VkError::Cancelled)));
        // Échéance nulle : rien n'est traité ⇒ erreur claire (jamais de texte vide silencieux).
        assert!(ocr_pdf_pages(scan(), &CancelToken::new(), Duration::ZERO, |_, _| Ok("x".into())).is_err());
    }

    #[test]
    fn vk30_slow_render_deducts_elapsed_from_ocr_timeout() {
        let deadline = Duration::from_millis(260);
        let render_delay = Duration::from_millis(90);
        let mut seen_timeout = None;
        let sel = ocr_pages_with_renderer(
            &[0],
            &CancelToken::new(),
            deadline,
            move |_, _| {
                std::thread::sleep(render_delay);
                Ok(b"\x89PNG".to_vec())
            },
            |_, timeout| {
                seen_timeout = Some(timeout);
                Ok("texte".into())
            },
        )
        .unwrap();
        assert_eq!(sel.with_text, 1);
        let timeout = seen_timeout.expect("ocr doit avoir été appelé");
        // Le délai passé à l'OCR doit être `deadline - render_elapsed` (≤ 190 ms, jamais 260 ms).
        assert!(timeout <= deadline.saturating_sub(Duration::from_millis(70)), "délai OCR non ajusté après rendu lent : {timeout:?}");
    }

    #[test]
    fn vk30_timeout_during_slow_render_aborts_promptly_and_preserves_partial_text() {
        let ocr_calls = AtomicUsize::new(0);
        let started = Instant::now();
        let sel = ocr_pages_with_renderer(
            &[0, 1],
            &CancelToken::new(),
            Duration::from_millis(150),
            |idx, _| {
                if idx == 1 {
                    // Simule une page très lente (2 s >> échéance 150 ms).
                    std::thread::sleep(Duration::from_secs(2));
                }
                Ok(b"\x89PNG".to_vec())
            },
            |_, _| {
                let n = ocr_calls.fetch_add(1, Ordering::SeqCst) + 1;
                Ok(format!("page {n}"))
            },
        )
        .unwrap();
        let elapsed = started.elapsed();
        assert!(elapsed < Duration::from_millis(800), "rendu lent a bloqué l'échéance : {elapsed:?}");
        assert_eq!(ocr_calls.load(Ordering::SeqCst), 1, "ocr ne doit pas être appelé pour la page 2");
        assert!(sel.truncated);
        assert!(sel.stopped_by_time);
        assert_eq!(sel.processed, 1);
        assert_eq!(sel.with_text, 1);

        let formatted = format_pdf_ocr(2, sel).unwrap();
        assert_eq!(formatted.text, "[page 1]\npage 1");
        assert!(formatted.meta.iter().any(|(k, v)| k == "ocr_tronque" && v.contains("échéance dépassée")));
    }

    #[test]
    fn vk30_cancel_during_slow_render_aborts_promptly_without_calling_ocr() {
        let cancel = CancelToken::new();
        let cancel_bg = cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            cancel_bg.cancel();
        });
        let ocr_calls = AtomicUsize::new(0);
        let started = Instant::now();
        let res = ocr_pages_with_renderer(
            &[0],
            &cancel,
            Duration::from_secs(10),
            |_, _| {
                std::thread::sleep(Duration::from_secs(2));
                Ok(b"\x89PNG".to_vec())
            },
            |_, _| {
                ocr_calls.fetch_add(1, Ordering::SeqCst);
                Ok("jamais".into())
            },
        );
        let elapsed = started.elapsed();
        assert!(matches!(res, Err(VkError::Cancelled)), "{res:?}");
        assert!(elapsed < Duration::from_millis(800), "annulation bloquée par le rendu : {elapsed:?}");
        assert_eq!(ocr_calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn vk29_selective_pages_ocr_only_requested_indices() {
        let mut seen = 0usize;
        let sel = ocr_pdf_selected_pages(scan(), &[1], &CancelToken::new(), Duration::from_secs(60), |png, _| {
            assert_eq!(&png[..4], b"\x89PNG");
            seen += 1;
            Ok("seconde page".into())
        })
        .unwrap();
        assert_eq!(seen, 1);
        assert_eq!(sel.requested, 1);
        assert_eq!(sel.processed, 1);
        assert_eq!(sel.with_text, 1);
        assert!(!sel.truncated);
        assert!(!sel.stopped_by_time);
        assert_eq!(sel.pages, vec![(1, PageOcr::Text("seconde page".into()))]);
    }
}
