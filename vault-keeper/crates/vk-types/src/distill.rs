//! Contrat de sortie du LLM pour l'étape `Distill` (et `Route` si aucune règle
//! ne tranche). Le LLM **propose** ; ce JSON est validé strictement avant
//! d'être transformé en `WritePlan` par `vk-plan`.

use crate::{VkError, VkResult};
use serde::{Deserialize, Serialize};

pub const MAX_TITLE: usize = 120;
pub const MAX_BODY: usize = 20_000;
pub const MAX_SUMMARY: usize = 600;
pub const MAX_TAGS: usize = 8;
pub const MAX_TAG_LEN: usize = 40;
pub const MAX_LINKS: usize = 10;
pub const MAX_RATIONALE: usize = 400;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DistillLink {
    /// Chemin relatif d'une note existante (sans `.md`).
    pub target: String,
    #[serde(default)]
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct DistillOutput {
    pub title: String,
    /// Dossier de premier niveau, doit figurer dans la liste autorisée.
    pub folder: String,
    #[serde(default = "default_type")]
    pub note_type: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub summary: String,
    pub body: String,
    #[serde(default)]
    pub links: Vec<DistillLink>,
    pub confidence: f32,
    #[serde(default)]
    pub rationale: String,
}

fn default_type() -> String {
    "note".into()
}

impl DistillOutput {
    /// Schéma JSON envoyé au fournisseur (format contraint). Les longueurs max
    /// empêchent les sorties qui s'emballent.
    pub fn json_schema(allowed_folders: &[String]) -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["title", "folder", "note_type", "tags", "summary", "body", "links", "confidence", "rationale"],
            "properties": {
                "title": {"type": "string", "maxLength": MAX_TITLE},
                "folder": {"type": "string", "enum": allowed_folders},
                "note_type": {"type": "string", "maxLength": 30},
                "tags": {"type": "array", "maxItems": MAX_TAGS, "items": {"type": "string", "maxLength": MAX_TAG_LEN}},
                "summary": {"type": "string", "maxLength": MAX_SUMMARY},
                "body": {"type": "string", "maxLength": MAX_BODY},
                "links": {"type": "array", "maxItems": MAX_LINKS, "items": {
                    "type": "object", "additionalProperties": false,
                    "required": ["target", "label"],
                    "properties": {"target": {"type": "string", "maxLength": 200}, "label": {"type": "string", "maxLength": 80}}
                }},
                "confidence": {"type": "number", "minimum": 0, "maximum": 1},
                "rationale": {"type": "string", "maxLength": MAX_RATIONALE}
            }
        })
    }

    /// Validation stricte, indépendante de ce que le fournisseur prétend avoir
    /// respecté. Toute violation ⇒ `InvalidOutput` (jamais d'écriture).
    pub fn validate(&self, allowed_folders: &[String]) -> VkResult<()> {
        let bad = |m: String| Err(VkError::InvalidOutput(m));
        if self.title.trim().is_empty() || self.title.chars().count() > MAX_TITLE {
            return bad("titre vide ou trop long".into());
        }
        if !allowed_folders.iter().any(|f| f == &self.folder) {
            return bad(format!("dossier hors liste autorisée : {}", self.folder));
        }
        if self.body.chars().count() > MAX_BODY {
            return bad("corps trop long".into());
        }
        if self.summary.chars().count() > MAX_SUMMARY {
            return bad("résumé trop long".into());
        }
        if self.rationale.chars().count() > MAX_RATIONALE {
            return bad("justification trop longue".into());
        }
        if !(0.0..=1.0).contains(&self.confidence) || self.confidence.is_nan() {
            return bad("confiance hors [0,1]".into());
        }
        if self.tags.len() > MAX_TAGS || self.tags.iter().any(|t| t.chars().count() > MAX_TAG_LEN) {
            return bad("trop de tags ou tag trop long".into());
        }
        if self.tags.iter().any(|t| t.chars().any(|c| c.is_whitespace() || "[]{}:#,\"'".contains(c))) {
            return bad("tag avec caractères interdits".into());
        }
        if self.note_type.chars().count() > 30 || !self.note_type.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_') {
            return bad("type de note invalide".into());
        }
        if self.links.len() > MAX_LINKS {
            return bad("trop de liens".into());
        }
        for l in &self.links {
            if !is_safe_relative(&l.target) {
                return bad(format!("lien non relatif ou dangereux : {}", l.target));
            }
        }
        Ok(())
    }
}

/// Chemin relatif « sûr » au sens lexical (le jail de `vk-vault` refait la
/// vérification sur le disque) : pas absolu, pas de `..`, pas de schéma d'URL,
/// pas de caractères de contrôle.
pub fn is_safe_relative(p: &str) -> bool {
    let p = p.trim();
    if p.is_empty() || p.len() > 300 {
        return false;
    }
    if p.starts_with('/') || p.starts_with('\\') || p.starts_with('~') {
        return false;
    }
    if p.contains("://") || p.contains('\0') || p.chars().any(|c| c.is_control()) {
        return false;
    }
    // lettre de lecteur Windows (C:) ou chemin UNC
    let b = p.as_bytes();
    if b.len() >= 2 && b[1] == b':' {
        return false;
    }
    !p.split(['/', '\\']).any(|seg| seg == ".." || seg == ".")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok() -> DistillOutput {
        DistillOutput {
            title: "Titre".into(),
            folder: "01-Cours".into(),
            note_type: "fiche".into(),
            tags: vec!["maths".into()],
            summary: "s".into(),
            body: "corps".into(),
            links: vec![DistillLink { target: "01-Cours/Autre".into(), label: "x".into() }],
            confidence: 0.9,
            rationale: "r".into(),
        }
    }
    fn folders() -> Vec<String> {
        vec!["01-Cours".into(), "00-Inbox".into()]
    }

    #[test]
    fn valid_passes() {
        ok().validate(&folders()).unwrap();
    }

    #[test]
    fn rejects_unknown_folder() {
        let mut o = ok();
        o.folder = "../etc".into();
        assert!(o.validate(&folders()).is_err());
    }

    #[test]
    fn rejects_traversal_links() {
        for bad in ["../x", "/etc/passwd", "C:/Windows", "a/../../b", "~/x", "http://evil", "a\0b", "\\\\srv\\share"] {
            let mut o = ok();
            o.links = vec![DistillLink { target: bad.into(), label: String::new() }];
            assert!(o.validate(&folders()).is_err(), "{bad} aurait dû être refusé");
        }
    }

    #[test]
    fn rejects_runaway_and_nan() {
        let mut o = ok();
        o.body = "x".repeat(MAX_BODY + 1);
        assert!(o.validate(&folders()).is_err());
        let mut o = ok();
        o.confidence = f32::NAN;
        assert!(o.validate(&folders()).is_err());
        let mut o = ok();
        o.tags = vec!["a b".into()];
        assert!(o.validate(&folders()).is_err());
    }

    #[test]
    fn schema_lists_folders() {
        let s = DistillOutput::json_schema(&folders());
        assert_eq!(s["properties"]["folder"]["enum"][0], "01-Cours");
    }
}
