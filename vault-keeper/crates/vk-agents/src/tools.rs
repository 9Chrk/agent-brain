//! Outils locaux **optionnels**, utilisés s'ils sont installés : OCR
//! (`tesseract`) et transcription audio (`whisper-cli` de whisper.cpp).
//! Ils tournent hors ligne ; l'app ne les télécharge jamais.

use crate::{run_sandboxed, which, RunSpec};
use std::path::Path;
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
            let bin = which("tesseract").ok_or_else(|| VkError::Other("OCR indisponible : installez tesseract (optionnel)".into()))?;
            let l = if lang.starts_with("fr") { "fra+eng" } else { "eng" };
            let out = run_sandboxed(
                RunSpec {
                    program: &bin,
                    args: vec![input.display().to_string(), "stdout".into(), "-l".into(), l.into()],
                    stdin: None,
                    extra_env: &["TESSDATA_PREFIX"],
                    timeout: Duration::from_secs(300),
                    cwd: None,
                },
                cancel,
            )?;
            if out.status != Some(0) {
                return Err(VkError::Other(format!("tesseract : {}", out.stderr.chars().take(200).collect::<String>())));
            }
            Ok(out.stdout)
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
