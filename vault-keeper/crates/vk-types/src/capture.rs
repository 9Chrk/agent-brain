//! Contrat de sortie du LLM pour la capture des sessions d'agents (`output = "capture"`).
//! Le LLM **propose** des faits ; ce JSON est validé strictement, puis `vk-plan`
//! construit les chemins (jamais repris du LLM).

use crate::{VkError, VkResult};
use serde::{Deserialize, Serialize};

pub const MAX_FACTS: usize = 8;
pub const MAX_FACT_TITLE: usize = 120;
pub const MAX_FACT_CONTENT: usize = 1500;
pub const MAX_FACT_RATIONALE: usize = 600;
pub const MAX_SOURCE_REFS: usize = 5;
pub const MAX_REF_LEN: usize = 200;
pub const MAX_RECAP_TITLE: usize = 120;
pub const MAX_RECAP_SUMMARY: usize = 3000;
pub const MAX_RECAP_ITEMS: usize = 10;
pub const MAX_RECAP_ITEM: usize = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FactKind {
    ArchitectureDecision,
    ResolvedBug,
    TechnicalConstraint,
    BusinessRule,
    ProjectMilestone,
    OpenTask,
    UserPreference,
}

impl FactKind {
    pub fn as_str(self) -> &'static str {
        match self {
            FactKind::ArchitectureDecision => "architecture_decision",
            FactKind::ResolvedBug => "resolved_bug",
            FactKind::TechnicalConstraint => "technical_constraint",
            FactKind::BusinessRule => "business_rule",
            FactKind::ProjectMilestone => "project_milestone",
            FactKind::OpenTask => "open_task",
            FactKind::UserPreference => "user_preference",
        }
    }
    pub const ALL: [&'static str; 7] = [
        "architecture_decision",
        "resolved_bug",
        "technical_constraint",
        "business_rule",
        "project_milestone",
        "open_task",
        "user_preference",
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FactStatus {
    Confirmed,
    Hypothesis,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapturedFact {
    pub kind: FactKind,
    pub status: FactStatus,
    pub title: String,
    pub content: String,
    #[serde(default)]
    pub rationale: String,
    #[serde(default)]
    pub source_refs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SessionRecap {
    pub title: String,
    pub summary: String,
    #[serde(default)]
    pub decisions: Vec<String>,
    #[serde(default)]
    pub next_steps: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaptureOutput {
    #[serde(default)]
    pub facts: Vec<CapturedFact>,
    #[serde(default)]
    pub recap: Option<SessionRecap>,
}

fn bad<T>(m: impl Into<String>) -> VkResult<T> {
    Err(VkError::InvalidOutput(m.into()))
}

/// Titre : une ligne, non vide, sans `[[` / `]]` (pas de lien injecté).
fn check_title(what: &str, t: &str, max: usize) -> VkResult<()> {
    if t.trim().is_empty() || t.chars().count() > max {
        return bad(format!("{what} : titre vide ou trop long"));
    }
    if t.contains(['\n', '\r']) {
        return bad(format!("{what} : titre sur plusieurs lignes"));
    }
    if t.contains("[[") || t.contains("]]") {
        return bad(format!("{what} : `[[` / `]]` interdits dans un titre"));
    }
    if t.chars().any(|c| c.is_control()) {
        return bad(format!("{what} : caractère de contrôle dans le titre"));
    }
    Ok(())
}

fn check_text(what: &str, t: &str, max: usize, required: bool) -> VkResult<()> {
    if required && t.trim().is_empty() {
        return bad(format!("{what} vide"));
    }
    if t.chars().count() > max {
        return bad(format!("{what} trop long"));
    }
    Ok(())
}

impl CaptureOutput {
    /// Schéma JSON envoyé au fournisseur ; les bornes empêchent les sorties qui s'emballent.
    pub fn json_schema() -> serde_json::Value {
        serde_json::json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["facts", "recap"],
            "properties": {
                "facts": {"type": "array", "maxItems": MAX_FACTS, "items": {
                    "type": "object", "additionalProperties": false,
                    "required": ["kind", "status", "title", "content", "rationale", "source_refs"],
                    "properties": {
                        "kind": {"type": "string", "enum": FactKind::ALL},
                        "status": {"type": "string", "enum": ["confirmed", "hypothesis"]},
                        "title": {"type": "string", "maxLength": MAX_FACT_TITLE},
                        "content": {"type": "string", "maxLength": MAX_FACT_CONTENT},
                        "rationale": {"type": "string", "maxLength": MAX_FACT_RATIONALE},
                        "source_refs": {"type": "array", "maxItems": MAX_SOURCE_REFS,
                            "items": {"type": "string", "maxLength": MAX_REF_LEN}}
                    }
                }},
                "recap": {"anyOf": [{"type": "null"}, {
                    "type": "object", "additionalProperties": false,
                    "required": ["title", "summary", "decisions", "next_steps"],
                    "properties": {
                        "title": {"type": "string", "maxLength": MAX_RECAP_TITLE},
                        "summary": {"type": "string", "maxLength": MAX_RECAP_SUMMARY},
                        "decisions": {"type": "array", "maxItems": MAX_RECAP_ITEMS,
                            "items": {"type": "string", "maxLength": MAX_RECAP_ITEM}},
                        "next_steps": {"type": "array", "maxItems": MAX_RECAP_ITEMS,
                            "items": {"type": "string", "maxLength": MAX_RECAP_ITEM}}
                    }
                }]}
            }
        })
    }

    /// Validation stricte, indépendante de ce que le fournisseur prétend respecter.
    pub fn validate(&self) -> VkResult<()> {
        if self.facts.len() > MAX_FACTS {
            return bad("trop de faits");
        }
        for (i, f) in self.facts.iter().enumerate() {
            let w = format!("fait {}", i + 1);
            check_title(&w, &f.title, MAX_FACT_TITLE)?;
            check_text(&format!("{w} : contenu"), &f.content, MAX_FACT_CONTENT, true)?;
            check_text(&format!("{w} : justification"), &f.rationale, MAX_FACT_RATIONALE, false)?;
            if f.source_refs.len() > MAX_SOURCE_REFS {
                return bad(format!("{w} : trop de références"));
            }
            for r in &f.source_refs {
                check_text(&format!("{w} : référence"), r, MAX_REF_LEN, true)?;
                if r.contains(['\n', '\r']) {
                    return bad(format!("{w} : référence sur plusieurs lignes"));
                }
            }
        }
        if let Some(r) = &self.recap {
            check_title("récap", &r.title, MAX_RECAP_TITLE)?;
            check_text("récap : résumé", &r.summary, MAX_RECAP_SUMMARY, true)?;
            for (name, items) in [("décisions", &r.decisions), ("prochaines étapes", &r.next_steps)] {
                if items.len() > MAX_RECAP_ITEMS {
                    return bad(format!("récap : trop de {name}"));
                }
                for it in items {
                    check_text(&format!("récap : {name}"), it, MAX_RECAP_ITEM, true)?;
                    if it.contains(['\n', '\r']) {
                        return bad(format!("récap : {name} sur plusieurs lignes"));
                    }
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fact() -> CapturedFact {
        CapturedFact {
            kind: FactKind::ResolvedBug,
            status: FactStatus::Confirmed,
            title: "Fuite mémoire du worker".into(),
            content: "Cause : handle non fermé. Solution : drop explicite.".into(),
            rationale: "reproduit puis corrigé".into(),
            source_refs: vec!["git commit abc123".into()],
        }
    }
    fn out() -> CaptureOutput {
        CaptureOutput {
            facts: vec![fact()],
            recap: Some(SessionRecap {
                title: "Session de debug".into(),
                summary: "Résumé".into(),
                decisions: vec!["d".into()],
                next_steps: vec!["n".into()],
            }),
        }
    }

    #[test]
    fn valid_passes_and_parses_json() {
        out().validate().unwrap();
        let j = r#"{"facts":[{"kind":"user_preference","status":"hypothesis","title":"t","content":"c","rationale":"","source_refs":[]}],"recap":null}"#;
        let o: CaptureOutput = serde_json::from_str(j).unwrap();
        assert_eq!(o.facts[0].kind, FactKind::UserPreference);
        o.validate().unwrap();
    }

    #[test]
    fn rejects_unknown_kind_and_fields() {
        let j = r#"{"facts":[{"kind":"path","status":"confirmed","title":"t","content":"c"}],"recap":null}"#;
        assert!(serde_json::from_str::<CaptureOutput>(j).is_err());
        let j = r#"{"facts":[],"recap":null,"path":"../x"}"#;
        assert!(serde_json::from_str::<CaptureOutput>(j).is_err());
    }

    #[test]
    fn rejects_bad_titles() {
        for t in ["", "  ", "a\nb", "lien [[Secret]]", "fin ]]", &"x".repeat(MAX_FACT_TITLE + 1)] {
            let mut o = out();
            o.facts[0].title = t.into();
            assert!(o.validate().is_err(), "{t:?} aurait dû être refusé");
        }
        let mut o = out();
        o.recap.as_mut().unwrap().title = "x [[y]]".into();
        assert!(o.validate().is_err());
    }

    #[test]
    fn rejects_runaway() {
        let mut o = out();
        o.facts = vec![fact(); MAX_FACTS + 1];
        assert!(o.validate().is_err());
        let mut o = out();
        o.facts[0].content = String::new();
        assert!(o.validate().is_err());
        let mut o = out();
        o.facts[0].content = "x".repeat(MAX_FACT_CONTENT + 1);
        assert!(o.validate().is_err());
        let mut o = out();
        o.recap.as_mut().unwrap().next_steps = vec!["a\nb".into()];
        assert!(o.validate().is_err());
    }

    #[test]
    fn schema_has_limits() {
        let s = CaptureOutput::json_schema();
        assert_eq!(s["properties"]["facts"]["maxItems"], MAX_FACTS);
        assert_eq!(s["properties"]["facts"]["items"]["properties"]["kind"]["enum"][1], "resolved_bug");
        assert_eq!(s["properties"]["facts"]["items"]["properties"]["title"]["maxLength"], MAX_FACT_TITLE);
    }
}
