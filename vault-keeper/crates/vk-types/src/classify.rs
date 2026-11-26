//! Classification d'un document (D2) : nature, langue, sensibilité, longueur…
//! Calculée de façon déterministe (`vk-route::classify`), puis éventuellement
//! affinée par un petit LLM qui ne fournit que `kind`, `lang`, `sensitivity`.
//! Le LLM peut **relever** la sensibilité, jamais la baisser.

use crate::{Sensitivity, VkError, VkResult};
use serde::{Deserialize, Serialize};

/// Nature d'un document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum DocKind {
    Cours,
    Code,
    Article,
    Notes,
    Transcript,
    Journal,
    Admin,
    Recette,
    #[default]
    Autre,
}

impl DocKind {
    pub const ALL: [DocKind; 9] = [
        DocKind::Cours,
        DocKind::Code,
        DocKind::Article,
        DocKind::Notes,
        DocKind::Transcript,
        DocKind::Journal,
        DocKind::Admin,
        DocKind::Recette,
        DocKind::Autre,
    ];

    pub fn as_str(&self) -> &'static str {
        match self {
            DocKind::Cours => "cours",
            DocKind::Code => "code",
            DocKind::Article => "article",
            DocKind::Notes => "notes",
            DocKind::Transcript => "transcript",
            DocKind::Journal => "journal",
            DocKind::Admin => "admin",
            DocKind::Recette => "recette",
            DocKind::Autre => "autre",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|k| k.as_str() == s)
    }
}

impl std::fmt::Display for DocKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Classe de longueur (en caractères).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum LengthClass {
    #[default]
    Short,
    Medium,
    Long,
}

impl LengthClass {
    pub const ALL: [LengthClass; 3] = [LengthClass::Short, LengthClass::Medium, LengthClass::Long];
    /// Seuil court / moyen (exclusif).
    pub const MEDIUM_FROM: usize = 2_000;
    /// Seuil moyen / long (exclusif).
    pub const LONG_FROM: usize = 20_000;

    pub fn of(chars: usize) -> Self {
        if chars < Self::MEDIUM_FROM {
            LengthClass::Short
        } else if chars < Self::LONG_FROM {
            LengthClass::Medium
        } else {
            LengthClass::Long
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            LengthClass::Short => "short",
            LengthClass::Medium => "medium",
            LengthClass::Long => "long",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|k| k.as_str() == s)
    }
}

/// Origine de la classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub enum ClassSource {
    #[default]
    Heuristic,
    Llm,
}

/// Résultat de l'étape `classify`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct Classification {
    pub kind: DocKind,
    /// Code ISO 639-1 (2 lettres minuscules) ou `"und"` (indéterminée).
    pub lang: String,
    pub sensitivity: Sensitivity,
    pub length: LengthClass,
    pub has_code: bool,
    pub has_math: bool,
    pub source: ClassSource,
}

/// Maximum de deux sensibilités (`Public < Private < Secret`).
pub fn max_sensitivity(a: Sensitivity, b: Sensitivity) -> Sensitivity {
    a.max(b)
}

impl Classification {
    /// Fusionne la sortie du LLM : `kind` et `lang` viennent du LLM, la
    /// sensibilité est le **max** (le LLM peut relever, jamais baisser) ;
    /// `length`, `has_code`, `has_math` restent déterministes.
    pub fn merge_llm(self, out: &ClassifyOutput) -> Classification {
        Classification {
            kind: out.kind,
            lang: out.lang.clone(),
            sensitivity: max_sensitivity(self.sensitivity, out.sensitivity),
            source: ClassSource::Llm,
            ..self
        }
    }
}

/// Sortie JSON stricte du classeur LLM.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct ClassifyOutput {
    pub kind: DocKind,
    pub lang: String,
    pub sensitivity: Sensitivity,
}

/// `lang` valide : 2 lettres ASCII minuscules, ou `"und"`.
pub fn is_valid_lang(s: &str) -> bool {
    s == "und" || (s.len() == 2 && s.bytes().all(|b| b.is_ascii_lowercase()))
}

impl ClassifyOutput {
    /// Schéma JSON envoyé au fournisseur (format contraint).
    pub fn json_schema() -> serde_json::Value {
        let kinds: Vec<&str> = DocKind::ALL.iter().map(DocKind::as_str).collect();
        serde_json::json!({
            "type": "object",
            "additionalProperties": false,
            "required": ["kind", "lang", "sensitivity"],
            "properties": {
                "kind": {"type": "string", "enum": kinds},
                "lang": {"type": "string", "minLength": 2, "maxLength": 3},
                "sensitivity": {"type": "string", "enum": ["public", "private", "secret"]}
            }
        })
    }

    pub fn validate(&self) -> VkResult<()> {
        if !is_valid_lang(&self.lang) {
            return Err(VkError::InvalidOutput(format!(
                "langue invalide « {} » (2 lettres minuscules ou « und »)",
                self.lang
            )));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base(s: Sensitivity) -> Classification {
        Classification {
            kind: DocKind::Notes,
            lang: "fr".into(),
            sensitivity: s,
            length: LengthClass::Medium,
            has_code: true,
            has_math: false,
            source: ClassSource::Heuristic,
        }
    }

    #[test]
    fn length_thresholds() {
        assert_eq!(LengthClass::of(0), LengthClass::Short);
        assert_eq!(LengthClass::of(1_999), LengthClass::Short);
        assert_eq!(LengthClass::of(2_000), LengthClass::Medium);
        assert_eq!(LengthClass::of(19_999), LengthClass::Medium);
        assert_eq!(LengthClass::of(20_000), LengthClass::Long);
    }

    #[test]
    fn kind_roundtrip() {
        for k in DocKind::ALL {
            assert_eq!(DocKind::parse(k.as_str()), Some(k));
        }
        assert_eq!(DocKind::parse(" Cours "), Some(DocKind::Cours));
        assert_eq!(DocKind::parse("zzz"), None);
    }

    #[test]
    fn llm_cannot_lower_sensitivity() {
        let out = ClassifyOutput { kind: DocKind::Code, lang: "en".into(), sensitivity: Sensitivity::Public };
        let m = base(Sensitivity::Secret).merge_llm(&out);
        assert_eq!(m.sensitivity, Sensitivity::Secret);
        assert_eq!(m.kind, DocKind::Code);
        assert_eq!(m.lang, "en");
        assert_eq!(m.source, ClassSource::Llm);
        assert!(m.has_code);
        assert_eq!(m.length, LengthClass::Medium);
    }

    #[test]
    fn llm_can_raise_sensitivity() {
        let out = ClassifyOutput { kind: DocKind::Admin, lang: "fr".into(), sensitivity: Sensitivity::Secret };
        assert_eq!(base(Sensitivity::Public).merge_llm(&out).sensitivity, Sensitivity::Secret);
    }

    #[test]
    fn output_validation() {
        let ok = |l: &str| {
            ClassifyOutput { kind: DocKind::Autre, lang: l.into(), sensitivity: Sensitivity::Private }.validate().is_ok()
        };
        assert!(ok("fr") && ok("und"));
        assert!(!ok("FR") && !ok("fra") && !ok("") && !ok("f1"));
    }

    #[test]
    fn output_denies_unknown_fields() {
        let bad = r#"{"kind":"cours","lang":"fr","sensitivity":"public","extra":1}"#;
        assert!(serde_json::from_str::<ClassifyOutput>(bad).is_err());
        let good = r#"{"kind":"cours","lang":"fr","sensitivity":"public"}"#;
        assert!(serde_json::from_str::<ClassifyOutput>(good).is_ok());
    }

    #[test]
    fn schema_is_strict() {
        let s = ClassifyOutput::json_schema();
        assert_eq!(s["additionalProperties"], false);
        assert_eq!(s["properties"]["kind"]["enum"].as_array().unwrap().len(), 9);
    }
}
