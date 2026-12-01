//! Prompts : `presets/prompts/<nom>.md` (presets utilisateur prioritaires),
//! variables `{{folders}}`, `{{inbox}}`, `{{language}}`, `{{catalog}}`.

use crate::Engine;
use vk_types::{VkError, VkResult};

pub fn template(e: &Engine, name: &str) -> VkResult<String> {
    // Un nom simple (`distill`) ou un sous-dossier unique (`actions/split`).
    let seg_ok = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if name.split('/').count() > 2 || !name.split('/').all(seg_ok) {
        return Err(VkError::Config(format!("nom de prompt invalide : {name}")));
    }
    for dir in [e.paths.user_presets(), e.presets_dir.clone()] {
        if let Ok(t) = std::fs::read_to_string(dir.join("prompts").join(format!("{name}.md"))) {
            return Ok(t);
        }
    }
    Err(VkError::Config(format!("prompt introuvable : {name}")))
}

pub(crate) fn lang_label(language: &str) -> &str {
    match language {
        "en" => "anglais",
        "fr" => "français",
        other => other,
    }
}

/// Remplacement en une seule passe (gauche → droite) des jetons `{{cle}}` :
/// une valeur substituée contenant elle-même `{{autre}}` n'est jamais ré-interprétée (VK-96).
pub(crate) fn substitute_once(tpl: &str, vars: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(tpl.len());
    let mut rest = tpl;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after_open = &rest[start + 2..];
        if let Some(end) = after_open.find("}}") {
            let key = &after_open[..end];
            if let Some((_, val)) = vars.iter().find(|(k, _)| *k == key) {
                out.push_str(val);
                rest = &after_open[end + 2..];
                continue;
            }
        }
        out.push('{');
        rest = &rest[start + 1..];
    }
    out.push_str(rest);
    out
}

pub fn render(e: &Engine, name: &str, folders: &[String], inbox: &str, language: &str, catalog: &[String]) -> VkResult<String> {
    let lang = lang_label(language);
    let folders_str = folders.join(", ");
    let cat = if catalog.is_empty() { "(aucune)".to_string() } else { catalog.join(", ") };
    Ok(substitute_once(&template(e, name)?, &[("folders", &folders_str), ("inbox", inbox), ("language", lang), ("catalog", &cat)]))
}
