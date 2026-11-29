//! Étapes `Detect` + `Convert` (+ `Redact` via [`redact`]).
//!
//! Registre de convertisseurs : chacun implémente [`Converter`]. Ajouter un
//! format = un fichier dans `src/converters/` + une ligne dans
//! [`Registry::default`] + une fixture (voir `docs/extending/add-converter.md`).
//!
//! Invariants : aucune IO réseau (le HTML n'est jamais « résolu », les images
//! distantes ne sont pas téléchargées), aucune écriture disque, limites de
//! taille contre les bombes de décompression.

pub mod capture;
pub mod converters;
pub mod courses;
pub mod pdf;
pub mod redact;

use sha2::{Digest, Sha256};
use vk_types::{VkError, VkResult};

/// Taille max d'un fichier ingéré (octets).
pub const MAX_INPUT: usize = 64 * 1024 * 1024;
/// Taille max d'un texte converti (caractères).
pub const MAX_TEXT: usize = 2_000_000;
/// Taille max décompressée d'une entrée d'archive (docx/odt/zip).
pub const MAX_UNZIPPED: u64 = 32 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Doc {
    pub title: String,
    pub text: String,
    /// Métadonnées utiles au routage (auteur, date, nombre de pages…).
    pub meta: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "tool")]
pub enum Converted {
    /// Un ou plusieurs documents texte (un export ChatGPT en produit plusieurs).
    Docs(Vec<Doc>),
    /// Nécessite un outil local optionnel (`tesseract`, `whisper`) exécuté par `vk-agents`.
    NeedsTool(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileKind {
    Markdown,
    Text,
    Pdf,
    Docx,
    Odt,
    Pptx,
    Odp,
    Xlsx,
    Ods,
    Epub,
    Ipynb,
    Bib,
    Eml,
    Html,
    Csv,
    Json,
    ChatExport,
    Image,
    Audio,
    Url,
    Unknown,
}

pub fn sha256_hex(b: &[u8]) -> String {
    hex::encode(Sha256::digest(b))
}

fn ext(name: &str) -> String {
    std::path::Path::new(name).extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
}

/// `Detect` : type à partir de l'extension **et** des octets magiques (un
/// `.pdf` qui n'en est pas un est traité comme inconnu).
pub fn detect(name: &str, bytes: &[u8]) -> FileKind {
    let e = ext(name);
    let head = &bytes[..bytes.len().min(512)];
    let is_zip = head.starts_with(b"PK\x03\x04");
    let is_pdf = head.starts_with(b"%PDF");
    let lname = name.to_ascii_lowercase();
    match e.as_str() {
        "md" | "markdown" => FileKind::Markdown,
        "txt" | "text" | "log" => FileKind::Text,
        "pdf" if is_pdf => FileKind::Pdf,
        "docx" if is_zip => FileKind::Docx,
        "odt" if is_zip => FileKind::Odt,
        "pptx" if is_zip => FileKind::Pptx,
        "odp" if is_zip => FileKind::Odp,
        "xlsx" if is_zip => FileKind::Xlsx,
        "ods" if is_zip => FileKind::Ods,
        "epub" if is_zip => FileKind::Epub,
        "ipynb" => FileKind::Ipynb,
        "bib" | "bibtex" => FileKind::Bib,
        "eml" => FileKind::Eml,
        "html" | "htm" | "xhtml" => FileKind::Html,
        "csv" | "tsv" => FileKind::Csv,
        "zip" if is_zip => FileKind::ChatExport,
        "json" if lname.ends_with("conversations.json") => FileKind::ChatExport,
        "json" | "jsonl" | "ndjson" => FileKind::Json,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "heic" | "tif" | "tiff" => FileKind::Image,
        "mp3" | "m4a" | "wav" | "ogg" | "flac" | "mp4" | "mov" | "webm" => FileKind::Audio,
        "url" | "webloc" => FileKind::Url,
        _ if is_pdf => FileKind::Pdf,
        _ => {
            let t = std::str::from_utf8(head).map(|s| s.trim_start().starts_with("http")).unwrap_or(false);
            if t && bytes.len() < 4096 && !bytes.contains(&b'\n') {
                FileKind::Url
            } else if std::str::from_utf8(bytes).is_ok() {
                FileKind::Text
            } else {
                FileKind::Unknown
            }
        }
    }
}

pub trait Converter: Send + Sync {
    fn id(&self) -> &'static str;
    fn accepts(&self, kind: FileKind) -> bool;
    fn convert(&self, name: &str, bytes: &[u8]) -> VkResult<Converted>;
}

pub struct Registry {
    converters: Vec<Box<dyn Converter>>,
}

impl Default for Registry {
    fn default() -> Self {
        use converters::*;
        Self {
            converters: vec![
                Box::new(PlainText),
                Box::new(PdfConverter),
                Box::new(OfficeConverter),
                Box::new(PresentationConverter),
                Box::new(SpreadsheetConverter),
                Box::new(EpubConverter),
                Box::new(NotebookConverter),
                Box::new(BibtexConverter),
                Box::new(EmailConverter),
                Box::new(HtmlConverter),
                Box::new(CsvConverter),
                Box::new(JsonConverter),
                Box::new(ChatExportConverter),
                Box::new(MediaConverter),
            ],
        }
    }
}

impl Registry {
    pub fn register(&mut self, c: Box<dyn Converter>) {
        // Les convertisseurs ajoutés passent avant ceux intégrés.
        self.converters.insert(0, c);
    }

    pub fn ids(&self) -> Vec<&'static str> {
        self.converters.iter().map(|c| c.id()).collect()
    }

    pub fn convert(&self, name: &str, bytes: &[u8]) -> VkResult<(FileKind, Converted)> {
        if bytes.len() > MAX_INPUT {
            return Err(VkError::Other(format!("{name} : fichier trop gros ({} Mo max)", MAX_INPUT / 1024 / 1024)));
        }
        let kind = detect(name, bytes);
        if kind == FileKind::Url {
            // P1 : l'app ne télécharge jamais une URL déposée.
            return Err(VkError::Egress("une URL déposée n'est pas téléchargée par l'app (confiez-la à votre agent CLI)".into()));
        }
        let c = self
            .converters
            .iter()
            .find(|c| c.accepts(kind))
            .ok_or_else(|| VkError::Other(format!("{name} : format non supporté ({kind:?})")))?;
        let mut out = c.convert(name, bytes)?;
        if let Converted::Docs(docs) = &mut out {
            for d in docs.iter_mut() {
                normalize_doc(d);
            }
        }
        Ok((kind, out))
    }
}

/// Normalisation commune de tout texte converti (convertisseur ou outil local comme l'OCR) :
/// borné à `MAX_TEXT` caractères (meta `tronque`) et sans `\0`.
pub fn normalize_doc(d: &mut Doc) {
    if d.text.chars().count() > MAX_TEXT {
        d.text = d.text.chars().take(MAX_TEXT).collect();
        d.meta.push(("tronque".into(), "oui".into()));
    }
    d.text = d.text.replace('\0', "");
}

/// Titre par défaut : nom de fichier sans extension.
pub fn title_from_name(name: &str) -> String {
    let stem = std::path::Path::new(name).file_stem().and_then(|s| s.to_str()).unwrap_or(name);
    stem.replace(['_', '-'], " ").trim().to_string()
}

#[cfg(test)]
mod tests;
