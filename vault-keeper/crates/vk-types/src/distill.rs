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
pub const MAX_NOTE_TYPE_LEN: usize = 30;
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
    default_type_name()
}

fn default_type_name() -> String {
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
                "note_type": {"type": "string", "maxLength": MAX_NOTE_TYPE_LEN},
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

    /// Normalise les champs « cosmétiques » que les LLM formatent souvent mal
    /// (`#cours`, `machine learning`, `Fiche de cours`…) **avant** `validate`.
    /// Fonction pure et déterministe ; elle ne touche ni au dossier, ni aux
    /// liens, ni aux longueurs du titre/corps (ces violations restent rejetées).
    ///
    /// - `tags` : voir [`normalize_tag`] ; vides supprimés, doublons retirés
    ///   (ordre conservé), au plus `MAX_TAGS`.
    /// - `note_type` : voir [`normalize_note_type`] ; vide ou invalide ⇒
    ///   `default_type` (lui-même normalisé, repli `note`).
    pub fn normalize(&mut self, default_type: &str) {
        let mut tags: Vec<String> = Vec::new();
        for t in self.tags.iter().filter_map(|t| normalize_tag(t)) {
            if !tags.contains(&t) {
                tags.push(t);
            }
            if tags.len() == MAX_TAGS {
                break;
            }
        }
        self.tags = tags;
        self.note_type =
            normalize_note_type(&self.note_type).or_else(|| normalize_note_type(default_type)).unwrap_or_else(default_type_name);
    }

    /// Validation stricte, indépendante de ce que le fournisseur prétend avoir
    /// respecté. Toute violation ⇒ `InvalidOutput` (jamais d'écriture).
    /// Les messages sont rédigés pour être affichés tels quels à l'utilisateur.
    /// Appeler [`DistillOutput::normalize`] avant pour tolérer les tags/types mal formatés.
    pub fn validate(&self, allowed_folders: &[String]) -> VkResult<()> {
        let bad = |m: String| Err(VkError::InvalidOutput(format!("la note proposée par le LLM est invalide : {m}")));
        if self.title.trim().is_empty() {
            return bad("le titre est vide".into());
        }
        if self.title.chars().count() > MAX_TITLE {
            return bad(format!("le titre dépasse {MAX_TITLE} caractères"));
        }
        if !allowed_folders.iter().any(|f| f == &self.folder) {
            return bad(format!(
                "le dossier « {} » n'existe pas dans ce coffre (dossiers autorisés : {})",
                self.folder,
                allowed_folders.join(", ")
            ));
        }
        if self.body.chars().count() > MAX_BODY {
            return bad(format!("le corps de la note dépasse {MAX_BODY} caractères"));
        }
        if self.summary.chars().count() > MAX_SUMMARY {
            return bad(format!("le résumé dépasse {MAX_SUMMARY} caractères"));
        }
        if self.rationale.chars().count() > MAX_RATIONALE {
            return bad(format!("la justification dépasse {MAX_RATIONALE} caractères"));
        }
        if !(0.0..=1.0).contains(&self.confidence) || self.confidence.is_nan() {
            return bad("la confiance doit être comprise entre 0 et 1".into());
        }
        if self.tags.len() > MAX_TAGS {
            return bad(format!("plus de {MAX_TAGS} tags"));
        }
        if let Some(t) = self.tags.iter().find(|t| t.chars().count() > MAX_TAG_LEN) {
            return bad(format!("le tag « {t} » dépasse {MAX_TAG_LEN} caractères"));
        }
        if let Some(t) = self.tags.iter().find(|t| t.chars().any(|c| c.is_whitespace() || "[]{}:#,\"'".contains(c))) {
            return bad(format!("le tag « {t} » contient un espace ou un caractère interdit"));
        }
        if self.note_type.chars().count() > MAX_NOTE_TYPE_LEN
            || self.note_type.is_empty()
            || !self.note_type.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_')
        {
            return bad(format!(
                "le type de note « {} » est invalide (1 à {MAX_NOTE_TYPE_LEN} caractères : lettres, chiffres, - ou _)",
                self.note_type
            ));
        }
        if self.links.len() > MAX_LINKS {
            return bad(format!("plus de {MAX_LINKS} liens"));
        }
        for l in &self.links {
            if !is_safe_relative(&l.target) {
                return bad(format!("le lien « {} » n'est pas un chemin relatif sûr", l.target));
            }
        }
        Ok(())
    }
}

/// Normalise un tag : retire les `#` de tête, minuscules, espaces → `-`,
/// supprime tout caractère hors lettres/chiffres Unicode, `-`, `_`, `/`
/// (tags imbriqués Obsidian), fusionne les `-` et `/` répétés, retire
/// `-`, `_`, `/` en bordure, tronque à `MAX_TAG_LEN`. `None` si vide.
pub fn normalize_tag(raw: &str) -> Option<String> {
    let s = raw.trim().trim_start_matches('#').to_lowercase();
    let mut out = String::new();
    for c in s.chars() {
        let c = if c.is_whitespace() { '-' } else { c };
        if !(c.is_alphanumeric() || matches!(c, '-' | '_' | '/')) {
            continue;
        }
        if matches!(c, '-' | '/') && out.ends_with(c) {
            continue;
        }
        out.push(c);
    }
    let t: String = out.trim_matches(['-', '_', '/']).chars().take(MAX_TAG_LEN).collect();
    // la troncature peut laisser un séparateur en fin de tag
    let t = t.trim_end_matches(['-', '_', '/']).to_string();
    (!t.is_empty()).then_some(t)
}

/// Normalise un type de note : minuscules, espaces → `-`, ne garde que
/// lettres/chiffres, `-`, `_` ; ≤ `MAX_NOTE_TYPE_LEN`. `None` si vide.
pub fn normalize_note_type(raw: &str) -> Option<String> {
    let mut out = String::new();
    for c in raw.trim().to_lowercase().chars() {
        let c = if c.is_whitespace() { '-' } else { c };
        if !(c.is_alphanumeric() || c == '-' || c == '_') || (c == '-' && out.ends_with('-')) {
            continue;
        }
        out.push(c);
    }
    let t: String = out.trim_matches(['-', '_']).chars().take(MAX_NOTE_TYPE_LEN).collect();
    let t = t.trim_end_matches(['-', '_']).to_string();
    (!t.is_empty()).then_some(t)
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
    fn normalizes_tags() {
        let mut o = ok();
        o.tags = [
            "#cours",
            "machine learning",
            "C++: avancé",
            "##",
            "Rust",
            "#rust",
            "rust",
            "réseaux neuronaux",
            "math/algèbre",
            "/a//b/",
            " [x],y ",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        o.normalize("note");
        assert_eq!(o.tags, ["cours", "machine-learning", "c-avancé", "rust", "réseaux-neuronaux", "math/algèbre", "a/b", "xy"]);
        o.validate(&folders()).unwrap();
    }

    #[test]
    fn normalize_caps_tags_and_length() {
        let mut o = ok();
        o.tags = (0..12).map(|i| format!("tag {i}")).collect();
        o.tags.insert(0, "é".repeat(100));
        o.normalize("note");
        assert_eq!(o.tags.len(), MAX_TAGS);
        assert_eq!(o.tags[0].chars().count(), MAX_TAG_LEN);
        o.validate(&folders()).unwrap();
        assert_eq!(normalize_tag(&format!("{}-b", "a".repeat(MAX_TAG_LEN - 1))).unwrap(), "a".repeat(MAX_TAG_LEN - 1));
    }

    #[test]
    fn normalizes_note_type() {
        let mut o = ok();
        o.note_type = "Fiche de cours".into();
        o.normalize("note");
        assert_eq!(o.note_type, "fiche-de-cours");
        o.note_type = "!!!".into();
        o.normalize("Fiche");
        assert_eq!(o.note_type, "fiche");
        o.note_type = "".into();
        o.normalize("???");
        assert_eq!(o.note_type, "note");
        o.note_type = "x".repeat(50);
        o.normalize("note");
        assert_eq!(o.note_type.len(), MAX_NOTE_TYPE_LEN);
        o.validate(&folders()).unwrap();
    }

    #[test]
    fn validate_stays_strict_and_readable() {
        let mut o = ok();
        o.tags = vec!["#cours".into()];
        let e = o.validate(&folders()).unwrap_err().to_string();
        assert!(e.contains("tag « #cours »"), "{e}");
        let mut o = ok();
        o.folder = "Nope".into();
        let e = o.validate(&folders()).unwrap_err().to_string();
        assert!(e.contains("« Nope » n'existe pas") && e.contains("01-Cours, 00-Inbox"), "{e}");
        let mut o = ok();
        o.note_type = "???".into();
        assert!(o.validate(&folders()).is_err());
    }

    #[test]
    fn schema_lists_folders() {
        let s = DistillOutput::json_schema(&folders());
        assert_eq!(s["properties"]["folder"]["enum"][0], "01-Cours");
    }
}
