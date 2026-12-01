//! PDF : extraction de texte, réparation de la table xref et rasterisation des pages.
//!
//! Tout est pur (octets → texte / octets → PNG, aucune IO). La rasterisation passe par
//! `hayro` (Rust pur, sans `unsafe`, analyseur tolérant aux xref cassées) ; l'OCR lui-même
//! est exécuté ailleurs (`vk-agents`, image par image). Voir ADR 0008.

use std::panic::{catch_unwind, AssertUnwindSafe};
use vk_types::{VkError, VkResult};

/// Bornes de l'OCR d'un PDF scanné : **un seul endroit** pour les régler.
pub mod limits {
    use std::time::Duration;
    /// Nombre max de pages OCRisées par document (le reste est signalé comme tronqué).
    pub const OCR_MAX_PAGES: usize = 200;
    /// Échéance globale de l'OCR d'un document.
    pub const OCR_DEADLINE: Duration = Duration::from_secs(20 * 60);
    /// Délai max accordé à tesseract pour une page.
    pub const OCR_PAGE_TIMEOUT: Duration = Duration::from_secs(120);
    /// Échelle de rasterisation (1.0 = 72 dpi ; 2.0 ≈ 144 dpi).
    pub const OCR_SCALE: f32 = 2.0;
    /// Côté max (pixels) d'une image rasterisée : l'échelle est réduite pour les pages géantes.
    pub const OCR_MAX_SIDE_PX: f32 = 3500.0;
}

/// Extrait le texte avec `pdf-extract`, isolé contre les paniques (PDF malformés).
pub fn extract_text(bytes: &[u8]) -> VkResult<String> {
    let owned = bytes.to_vec();
    match catch_unwind(move || pdf_extract::extract_text_from_mem(&owned)) {
        Ok(Ok(t)) => Ok(t),
        Ok(Err(e)) => Err(VkError::Other(e.to_string())),
        Err(_) => Err(VkError::Other("PDF malformé (panique interne)".into())),
    }
}

/// Extrait le texte page par page avec `pdf-extract`, isolé contre les paniques.
pub fn extract_text_by_pages(bytes: &[u8]) -> VkResult<Vec<String>> {
    let owned = bytes.to_vec();
    match catch_unwind(move || pdf_extract::extract_text_from_mem_by_pages(&owned)) {
        Ok(Ok(pages)) => Ok(pages),
        Ok(Err(e)) => Err(VkError::Other(e.to_string())),
        Err(_) => Err(VkError::Other("PDF malformé (panique interne)".into())),
    }
}

fn clean_pdf_text(t: &str) -> String {
    t.lines().map(str::trim_end).collect::<Vec<_>>().join("\n")
}

/// Reconstruit une table xref classique à partir d'un scan linéaire des `N G obj`.
///
/// Borné : un seul passage regex sur les octets (linéaire). Retourne `None` si aucun objet
/// ni catalogue n'est trouvé (objets compressés dans des `ObjStm` non pris en charge : on
/// bascule alors sur l'OCR rasterisé). Les octets réparés = original + nouvelle xref +
/// trailer + `startxref` ajoutés à la fin (la dernière `startxref` gagne).
pub fn repair_xref(bytes: &[u8]) -> Option<Vec<u8>> {
    use regex::bytes::Regex;
    use std::sync::OnceLock;
    static OBJ: OnceLock<Regex> = OnceLock::new();
    static CAT: OnceLock<Regex> = OnceLock::new();
    let obj = OBJ.get_or_init(|| Regex::new(r"(?-u)(?:^|[\r\n\s])(\d{1,10})[ \t]+(\d{1,5})[ \t]+obj\b").expect("regex statique"));
    let cat = CAT.get_or_init(|| Regex::new(r"(?-u)/Type\s*/Catalog\b").expect("regex statique"));

    // (numéro, génération, offset du premier chiffre) ; le dernier objet gagne (mises à jour incrémentales).
    let mut starts: Vec<(u32, u16, usize)> = Vec::new();
    for c in obj.captures_iter(bytes) {
        let (num, gen) = (c.get(1)?, c.get(2)?);
        let n: u32 = std::str::from_utf8(num.as_bytes()).ok()?.parse().ok()?;
        let g: u16 = std::str::from_utf8(gen.as_bytes()).ok()?.parse().unwrap_or(0);
        starts.push((n, g, num.start()));
    }
    if starts.is_empty() {
        return None;
    }
    let max_obj = starts.iter().map(|s| s.0).max()?;
    if max_obj > 5_000_000 {
        return None; // numéro aberrant : table énorme, on abandonne
    }
    // Catalogue : dernier `/Type /Catalog` ; l'objet qui le contient = dernier `obj` démarré avant.
    let cat_pos = cat.find_iter(bytes).last()?.start();
    let root = starts.iter().filter(|s| s.2 <= cat_pos).max_by_key(|s| s.2)?;

    let size = max_obj as usize + 1;
    let mut table: Vec<Option<(usize, u16)>> = vec![None; size];
    for &(n, g, off) in &starts {
        table[n as usize] = Some((off, g));
    }
    table[0] = None; // l'objet 0 est toujours libre
    let mut out = bytes.to_vec();
    if !out.ends_with(b"\n") {
        out.push(b'\n');
    }
    let xref_off = out.len();
    let mut x = format!("xref\n0 {size}\n");
    for (i, e) in table.iter().enumerate() {
        match e {
            Some((off, g)) => x.push_str(&format!("{off:010} {g:05} n \n")),
            None if i == 0 => x.push_str("0000000000 65535 f \n"),
            None => x.push_str("0000000000 00000 f \n"),
        }
    }
    x.push_str(&format!("trailer\n<< /Size {size} /Root {} {} R >>\nstartxref\n{xref_off}\n%%EOF\n", root.0, root.1));
    out.extend_from_slice(x.as_bytes());
    Some(out)
}

/// Issue de l'analyse d'un PDF.
#[derive(Debug, PartialEq, Eq)]
pub enum PdfText {
    /// Texte extrait (éventuellement après réparation de la xref).
    Text(String),
    /// Pas de texte exploitable mais le PDF est rasterisable : OCR nécessaire.
    NeedsOcr,
}

/// Issue de l'analyse page par page d'un PDF (détecte les documents mixtes texte + scans).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PdfPageAnalysis {
    /// Toutes les pages contiennent du texte numérique exploitable.
    Text(String),
    /// Aucune page n'a de texte exploitable, mais le PDF est rasterisable : OCR complet nécessaire.
    NeedsOcr,
    /// Document mixte : certaines pages ont du texte numérique (`Some`) et d'autres
    /// (indices 0-based dans `missing_pages`) sont vides/scannées.
    Mixed { pages: Vec<Option<String>>, missing_pages: Vec<usize> },
}

/// Analyse page par page : extraction directe, réparation de la xref si besoin, recoupement du
/// nombre de pages via [`PdfRaster::open`] et détection des PDF mixtes texte + scans.
pub fn analyze_pages(bytes: &[u8]) -> VkResult<PdfPageAnalysis> {
    let mut last_err = None;
    let mut extracted = match extract_text_by_pages(bytes) {
        Ok(pages) => Some(pages),
        Err(e) => {
            last_err = Some(e.to_string());
            None
        }
    };
    if extracted.is_none() {
        if let Some(fixed) = repair_xref(bytes) {
            match extract_text_by_pages(&fixed) {
                Ok(pages) => extracted = Some(pages),
                Err(e) => last_err = Some(e.to_string()),
            }
        }
    }

    let raster = PdfRaster::open(bytes);
    let raster_count = raster.as_ref().map(PdfRaster::page_count).unwrap_or(0);

    let Some(raw_pages) = extracted else {
        return match raster {
            Ok(r) if r.page_count() > 0 => Ok(PdfPageAnalysis::NeedsOcr),
            Ok(_) => Err(VkError::Other("PDF sans page".into())),
            Err(e) => Err(VkError::Other(format!("PDF illisible même après réparation ({})", last_err.unwrap_or_else(|| e.to_string())))),
        };
    };

    let total_pages = raw_pages.len().max(raster_count);
    if total_pages == 0 {
        return match raster {
            Ok(_) => Err(VkError::Other("PDF sans page".into())),
            Err(e) => Err(VkError::Other(format!("PDF illisible même après réparation ({})", last_err.unwrap_or_else(|| e.to_string())))),
        };
    }

    let mut pages = Vec::with_capacity(total_pages);
    let mut missing_pages = Vec::new();
    for idx in 0..total_pages {
        let text = raw_pages.get(idx).map(|s| clean_pdf_text(s)).filter(|s| !s.trim().is_empty()).map(|s| s.trim().to_string());
        if text.is_none() {
            missing_pages.push(idx);
        }
        pages.push(text);
    }

    if missing_pages.len() == total_pages {
        return match raster {
            Ok(r) if r.page_count() > 0 => Ok(PdfPageAnalysis::NeedsOcr),
            Ok(_) => Err(VkError::Other("PDF sans page".into())),
            Err(e) => Err(VkError::Other(format!("PDF illisible même après réparation ({})", last_err.unwrap_or_else(|| e.to_string())))),
        };
    }

    if missing_pages.is_empty() {
        let joined = pages.into_iter().flatten().collect::<Vec<_>>().join("\n\n");
        return Ok(PdfPageAnalysis::Text(joined));
    }

    Ok(PdfPageAnalysis::Mixed { pages, missing_pages })
}

/// Texte d'un PDF : extraction directe, puis après réparation de la xref, puis OCR.
/// Erreur claire (français) si le PDF n'est ni lisible ni rasterisable.
pub fn analyze(name: &str, bytes: &[u8]) -> VkResult<PdfText> {
    let first = extract_text(bytes);
    if let Ok(t) = &first {
        let t = clean_pdf_text(t);
        if !t.trim().is_empty() {
            return Ok(PdfText::Text(t));
        }
    }
    let mut last_err = first.as_ref().err().map(|e| e.to_string());
    if first.is_err() {
        if let Some(fixed) = repair_xref(bytes) {
            match extract_text(&fixed) {
                Ok(t) => {
                    let t = clean_pdf_text(&t);
                    if !t.trim().is_empty() {
                        return Ok(PdfText::Text(t));
                    }
                }
                Err(e) => last_err = Some(e.to_string()),
            }
        }
    }
    // Texte vide (scan) ou illisible pour pdf-extract : la rasterisation tranche.
    match PdfRaster::open(bytes) {
        Ok(r) if r.page_count() > 0 => Ok(PdfText::NeedsOcr),
        Ok(_) => Err(VkError::Other(format!("{name} : PDF sans page"))),
        Err(e) => {
            Err(VkError::Other(format!("{name} : PDF illisible même après réparation ({})", last_err.unwrap_or_else(|| e.to_string()))))
        }
    }
}

/// PDF ouvert pour être rasterisé page par page (en mémoire).
pub struct PdfRaster {
    pdf: hayro::hayro_syntax::Pdf,
}

impl PdfRaster {
    /// Ouvre un PDF (analyseur tolérant). Erreur si vraiment illisible.
    pub fn open(bytes: &[u8]) -> VkResult<Self> {
        let owned = bytes.to_vec();
        let res = catch_unwind(AssertUnwindSafe(|| hayro::hayro_syntax::Pdf::new(owned)));
        match res {
            Ok(Ok(pdf)) => Ok(Self { pdf }),
            Ok(Err(e)) => Err(VkError::Other(format!("PDF non rasterisable : {e:?}"))),
            Err(_) => Err(VkError::Other("PDF non rasterisable (panique interne)".into())),
        }
    }

    pub fn page_count(&self) -> usize {
        self.pdf.pages().len()
    }

    /// Rend la page `index` (à partir de 0) en PNG, fond blanc. `scale` est réduit si la
    /// page dépasserait [`limits::OCR_MAX_SIDE_PX`] pixels de côté.
    pub fn render_png(&self, index: usize, scale: f32) -> VkResult<Vec<u8>> {
        let pages = self.pdf.pages();
        let page = pages.get(index).ok_or_else(|| VkError::Other(format!("page {} absente", index + 1)))?;
        let res = catch_unwind(AssertUnwindSafe(|| {
            let (w, h) = page.render_dimensions();
            let side = w.max(h).max(1.0);
            let s = scale.min(limits::OCR_MAX_SIDE_PX / side).max(0.05);
            let cache = hayro::RenderCache::new();
            let interp = hayro::hayro_interpret::InterpreterSettings::default();
            let ps = hayro::PixmapSettings { x_scale: s, y_scale: s, bg_color: hayro::vello_cpu::color::palette::css::WHITE };
            hayro::render(page, &cache, &interp, &hayro::RenderSettings::default(), &ps).into_png()
        }));
        match res {
            Ok(Ok(png)) => Ok(png),
            Ok(Err(e)) => Err(VkError::Other(format!("page {} : encodage PNG impossible ({e:?})", index + 1))),
            Err(_) => Err(VkError::Other(format!("page {} : rendu impossible (panique interne)", index + 1))),
        }
    }
}
