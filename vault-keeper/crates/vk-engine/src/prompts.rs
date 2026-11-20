//! Prompts : `presets/prompts/<nom>.md` (presets utilisateur prioritaires),
//! variables `{{folders}}`, `{{inbox}}`, `{{language}}`, `{{catalog}}`.

use crate::Engine;
use vk_types::{VkError, VkResult};

pub fn template(e: &Engine, name: &str) -> VkResult<String> {
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err(VkError::Config(format!("nom de prompt invalide : {name}")));
    }
    for dir in [e.paths.user_presets(), e.presets_dir.clone()] {
        if let Ok(t) = std::fs::read_to_string(dir.join("prompts").join(format!("{name}.md"))) {
            return Ok(t);
        }
    }
    Err(VkError::Config(format!("prompt introuvable : {name}")))
}

pub fn render(e: &Engine, name: &str, folders: &[String], inbox: &str, language: &str, catalog: &[String]) -> VkResult<String> {
    let lang = match language {
        "en" => "anglais",
        "fr" => "français",
        other => other,
    };
    let cat = if catalog.is_empty() { "(aucune)".to_string() } else { catalog.join(", ") };
    Ok(template(e, name)?
        .replace("{{folders}}", &folders.join(", "))
        .replace("{{inbox}}", inbox)
        .replace("{{language}}", lang)
        .replace("{{catalog}}", &cat))
}
