//! Outils locaux optionnels de l'étape `Convert` (`Converted::NeedsTool`) : OCR et transcription.
//!
//! Un PDF scanné n'est **jamais** passé brut à tesseract : on le rasterise page par page
//! (`vk_ingest::pdf::PdfRaster`, en mémoire, depuis l'artefact `raw`) puis chaque image est
//! OCRisée par `vk-agents`. Bornes (pages, échéance, délai par page) : `vk_ingest::pdf::limits`.

use crate::*;
use std::time::{Duration, Instant};
use vk_ingest::pdf::{limits, PdfRaster};
use vk_ingest::{Doc, FileKind};
use vk_types::provider::CancelToken;

/// Résultat de l'OCR d'un PDF : texte paginé + métadonnées.
pub(crate) struct PdfOcr {
    pub text: String,
    pub meta: Vec<(String, String)>,
}

/// Tronque un message d'erreur technique pour l'afficher à l'utilisateur.
fn court(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect()
}

/// Boucle OCR page par page. `ocr(png, délai_max)` est injectable (tests sans tesseract).
pub(crate) fn ocr_pdf_pages(
    raster: &PdfRaster,
    cancel: &CancelToken,
    deadline: Duration,
    mut ocr: impl FnMut(&[u8], Duration) -> VkResult<String>,
) -> VkResult<PdfOcr> {
    let total = raster.page_count();
    let limit = total.min(limits::OCR_MAX_PAGES);
    let started = Instant::now();
    let mut out = String::new();
    let (mut with_text, mut processed) = (0usize, 0usize);
    let mut first_err: Option<String> = None;
    let mut stopped_by_time = false;
    for i in 0..limit {
        if cancel.is_cancelled() {
            return Err(VkError::Cancelled);
        }
        let left = deadline.saturating_sub(started.elapsed());
        if left.is_zero() {
            stopped_by_time = true;
            break;
        }
        processed += 1;
        let page = i + 1;
        let res = raster.render_png(i, limits::OCR_SCALE).and_then(|png| ocr(&png, limits::OCR_PAGE_TIMEOUT.min(left)));
        match res {
            Ok(t) if !t.trim().is_empty() => {
                with_text += 1;
                out.push_str(&format!("[page {page}]\n{}\n\n", t.trim()));
            }
            Ok(_) => {} // page blanche
            Err(VkError::Cancelled) => return Err(VkError::Cancelled),
            Err(e) => {
                first_err.get_or_insert_with(|| court(&e.to_string()));
                out.push_str(&format!("[page {page} : OCR impossible]\n\n"));
            }
        }
    }
    if with_text == 0 {
        let why = first_err.map(|e| format!(" (première erreur : {e})")).unwrap_or_else(|| " (pages sans texte reconnu)".into());
        return Err(VkError::Other(format!("OCR : aucune page n'a donné de texte{why}")));
    }
    let mut meta = vec![("outil".into(), "ocr".into()), ("pages_ocr".into(), format!("{with_text}/{total}"))];
    if processed < total {
        let raison = if stopped_by_time { "échéance dépassée" } else { "limite de pages" };
        meta.push(("ocr_tronque".into(), format!("{processed} page(s) sur {total} traitée(s) ({raison})")));
    }
    Ok(PdfOcr { text: out.trim_end().to_string(), meta })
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
                let raster = PdfRaster::open(raw).map_err(|e| VkError::Other(format!("{} : {e}", job.source.name)))?;
                let o = ocr_pdf_pages(&raster, &cancel, limits::OCR_DEADLINE, |png, t| vk_agents::tools::ocr_image(png, &lang, t, &cancel))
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
        // Autres outils (transcription) : fichier source nécessaire.
        let path = job
            .source
            .path
            .clone()
            .filter(|p| Path::new(p).is_file())
            .ok_or_else(|| VkError::Other(format!("outil {tool} : fichier source introuvable")))?;
        let whisper_model = self.profile().app.whisper_model.clone();
        match vk_agents::tools::run_with_model(tool, Path::new(&path), &lang, whisper_model.as_deref(), &cancel) {
            Ok(text) => Ok(Ok(Doc { title, text, meta: vec![("outil".into(), tool.into())] })),
            // Outil optionnel absent : job ignoré proprement (pas de réessai en boucle).
            Err(e) if vk_agents::which("whisper-cli").is_none() => Ok(Err(e.to_string())),
            Err(e) => Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan() -> PdfRaster {
        let b = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../vk-ingest/tests/fixtures/pdf/scanne.pdf")).unwrap();
        PdfRaster::open(&b).unwrap()
    }

    #[test]
    fn pages_ocr_concatenees_avec_separateur() {
        let mut n = 0;
        let o = ocr_pdf_pages(&scan(), &CancelToken::new(), Duration::from_secs(60), |png, _| {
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
        let o = ocr_pdf_pages(&scan(), &CancelToken::new(), Duration::from_secs(60), |_, _| {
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
        let e = ocr_pdf_pages(&scan(), &CancelToken::new(), Duration::from_secs(60), |_, _| Err(VkError::Other("boum".into())))
            .err()
            .unwrap()
            .to_string();
        assert!(e.contains("aucune page n'a donné de texte") && e.contains("boum"), "{e}");
    }

    #[test]
    fn annulation_entre_les_pages_et_echeance() {
        let c = CancelToken::new();
        c.cancel();
        assert!(matches!(ocr_pdf_pages(&scan(), &c, Duration::from_secs(60), |_, _| Ok("x".into())), Err(VkError::Cancelled)));
        // Échéance nulle : rien n'est traité ⇒ erreur claire (jamais de texte vide silencieux).
        assert!(ocr_pdf_pages(&scan(), &CancelToken::new(), Duration::ZERO, |_, _| Ok("x".into())).is_err());
    }
}
