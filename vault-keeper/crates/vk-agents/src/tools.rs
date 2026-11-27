//! Outils locaux **optionnels**, utilisés s'ils sont installés : OCR
//! (`tesseract`) et transcription audio (`whisper-cli` de whisper.cpp).
//! Ils tournent hors ligne ; l'app ne les télécharge jamais.

use crate::{run_sandboxed, which, RunSpec};
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;
use vk_types::provider::CancelToken;
use vk_types::{VkError, VkResult};

pub fn available() -> Vec<(&'static str, bool)> {
    vec![("ocr (tesseract)", which("tesseract").is_some()), ("transcribe (whisper-cli)", which("whisper-cli").is_some())]
}

/// Exécute l'outil demandé par `vk-ingest` (`Converted::NeedsTool`).
pub fn run(tool: &str, input: &Path, lang: &str, cancel: &CancelToken) -> VkResult<String> {
    match tool {
        "ocr" => {
            // Jamais de PDF brut : tesseract ne lit que des images (les PDF sont rasterisés
            // par `vk-ingest::pdf` puis OCRisés page par page via `ocr_image`).
            let bytes = std::fs::read(input).map_err(|e| VkError::Other(format!("lecture de l'image : {e}")))?;
            ocr_image(&bytes, lang, Duration::from_secs(300), cancel)
        }
        "transcribe" => {
            let bin = which("whisper-cli")
                .ok_or_else(|| VkError::Other("transcription indisponible : installez whisper.cpp (optionnel)".into()))?;
            let model = std::env::var("VK_WHISPER_MODEL")
                .map_err(|_| VkError::Config("VK_WHISPER_MODEL (chemin du modèle ggml) non défini".into()))?;
            let out = run_sandboxed(
                RunSpec {
                    program: &bin,
                    args: vec![
                        "-m".into(),
                        model,
                        "-f".into(),
                        input.display().to_string(),
                        "-nt".into(),
                        "-l".into(),
                        lang.chars().take(2).collect(),
                    ],
                    stdin: None,
                    extra_env: &[],
                    timeout: Duration::from_secs(1800),
                    cwd: None,
                },
                cancel,
            )?;
            Ok(out.stdout)
        }
        other => Err(VkError::Other(format!("outil inconnu : {other}"))),
    }
}

/// Message affiché (et enregistré sur le job `Skipped`) quand tesseract est absent.
pub const OCR_MISSING: &str = "OCR indisponible : tesseract n'est pas installé. macOS : `brew install tesseract tesseract-lang` · \
Linux : `sudo apt install tesseract-ocr tesseract-ocr-fra` · puis relance les jobs : `vk retry --failed`";

/// Le message d'un job `Skipped` indique-t-il un outil local absent (OCR, transcription) ?
/// Ces jobs repartent avec `vk retry --failed` une fois l'outil installé.
pub fn is_tool_missing(message: &str) -> bool {
    message.starts_with("OCR indisponible") || message.starts_with("transcription indisponible")
}

/// Commande d'installation conseillée (diagnostic `vk doctor`).
pub const OCR_INSTALL_HINT: &str =
    "macOS : `brew install tesseract tesseract-lang` · Linux : `sudo apt install tesseract-ocr tesseract-ocr-fra`";

/// Langues OCR installées (`tesseract --list-langs`), mises en cache pour le tesseract du `PATH`.
fn installed_langs(bin: &Path) -> Vec<String> {
    let out = run_sandboxed(
        RunSpec {
            program: bin,
            args: vec!["--list-langs".into()],
            stdin: None,
            extra_env: &["TESSDATA_PREFIX"],
            timeout: Duration::from_secs(15),
            cwd: None,
        },
        &CancelToken::new(),
    );
    match out {
        Ok(o) => o.stdout.lines().skip(1).map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect(),
        Err(_) => vec![],
    }
}

fn has_fra(bin: &Path) -> bool {
    static CACHE: OnceLock<bool> = OnceLock::new();
    *CACHE.get_or_init(|| installed_langs(bin).iter().any(|l| l == "fra"))
}

/// Langue tesseract : `fra+eng` si l'app est en français **et** `fra` est installé, sinon `eng`.
pub fn ocr_lang(bin: &Path, app_lang: &str) -> &'static str {
    if app_lang.starts_with("fr") && has_fra(bin) {
        "fra+eng"
    } else {
        "eng"
    }
}

/// OCR d'une image PNG/JPEG en mémoire avec le tesseract du `PATH`.
pub fn ocr_image(image: &[u8], app_lang: &str, timeout: Duration, cancel: &CancelToken) -> VkResult<String> {
    let bin = which("tesseract").ok_or_else(|| VkError::Other(OCR_MISSING.into()))?;
    let lang = ocr_lang(&bin, app_lang);
    ocr_image_with(&bin, image, lang, timeout, cancel)
}

/// Comme [`ocr_image`] avec un binaire et une langue explicites (tests, binaire injectable).
/// L'image est écrite dans un dossier temporaire privé, supprimé ensuite ; il sert aussi de `cwd`.
pub fn ocr_image_with(bin: &Path, image: &[u8], lang: &str, timeout: Duration, cancel: &CancelToken) -> VkResult<String> {
    let dir = tempfile::tempdir().map_err(|e| VkError::Other(format!("dossier temporaire : {e}")))?;
    std::fs::write(dir.path().join("page.img"), image).map_err(|e| VkError::Other(format!("écriture de l'image : {e}")))?;
    let out = run_sandboxed(
        RunSpec {
            program: bin,
            args: vec!["page.img".into(), "stdout".into(), "-l".into(), lang.into()],
            stdin: None,
            extra_env: &["TESSDATA_PREFIX"],
            timeout,
            cwd: Some(dir.path()),
        },
        cancel,
    )?;
    if out.status != Some(0) {
        let detail: String = out.stderr.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(200).collect();
        return Err(VkError::Other(format!("tesseract a échoué (code {:?}) : {detail}", out.status)));
    }
    Ok(out.stdout)
}

/// État de l'OCR pour `vk doctor`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OcrStatus {
    /// Version de tesseract si présent.
    pub tesseract: Option<String>,
    /// Données de langue française installées ?
    pub fra: bool,
}

pub fn ocr_status() -> OcrStatus {
    let Some(bin) = which("tesseract") else { return OcrStatus { tesseract: None, fra: false } };
    let version = run_sandboxed(
        RunSpec {
            program: &bin,
            args: vec!["--version".into()],
            stdin: None,
            extra_env: &["TESSDATA_PREFIX"],
            timeout: Duration::from_secs(15),
            cwd: None,
        },
        &CancelToken::new(),
    )
    .ok()
    .and_then(|o| o.stdout.lines().chain(o.stderr.lines()).next().map(|l| l.trim().to_string()))
    .filter(|l| !l.is_empty())
    .unwrap_or_else(|| "version inconnue".into());
    OcrStatus { tesseract: Some(version), fra: has_fra(&bin) }
}
