//! Configuration du routage LLM par contenu (D2) : classeur + table `[[llm.routes]]`.

use crate::Profile;
use serde::{Deserialize, Serialize};
use vk_types::actions::ActionKind;
use vk_types::classify::{is_valid_lang, DocKind, LengthClass};

/// Une valeur ou une liste de valeurs (« l'un de »). `"fr"` ou `["fr", "en"]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum OneOrMany<T> {
    One(T),
    Many(Vec<T>),
}

impl<T: PartialEq> OneOrMany<T> {
    pub fn contains(&self, v: &T) -> bool {
        match self {
            OneOrMany::One(x) => x == v,
            OneOrMany::Many(xs) => xs.contains(v),
        }
    }
    pub fn as_slice(&self) -> &[T] {
        match self {
            OneOrMany::One(x) => std::slice::from_ref(x),
            OneOrMany::Many(xs) => xs,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ClassifierMode {
    /// LLM seulement si un fournisseur local actif existe, sinon heuristique.
    #[default]
    Auto,
    Heuristic,
    Llm,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassifierCfg {
    #[serde(default)]
    pub mode: ClassifierMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    /// Nombre max de caractères envoyés au classeur LLM.
    #[serde(default = "d_max_input")]
    pub max_input_chars: usize,
}

fn d_max_input() -> usize {
    4000
}

impl Default for ClassifierCfg {
    fn default() -> Self {
        Self { mode: ClassifierMode::Auto, provider: None, max_input_chars: d_max_input() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ReviewMode {
    /// Le relecteur corrige le brouillon du rédacteur.
    #[default]
    Review,
    /// Les deux produisent ; désaccord ⇒ revue humaine.
    Vote,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteReview {
    pub provider: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default)]
    pub mode: ReviewMode,
}

/// Conditions d'une route ; champ absent = indifférent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct RouteWhen {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<OneOrMany<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lang: Option<OneOrMany<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sensitivity: Option<OneOrMany<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<OneOrMany<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub has_code: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub has_math: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LlmRoute {
    pub name: String,
    #[serde(default)]
    pub when: RouteWhen,
    pub provider: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Action D4 (`create`, `split`…).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review: Option<RouteReview>,
}

fn sensitivity_ok(s: &str) -> bool {
    matches!(s, "public" | "private" | "secret")
}

impl Profile {
    /// Validation de `[llm.classifier]`, `[[llm.routes]]` et des `write_action`.
    pub(crate) fn validate_llm_routes(&self, e: &mut Vec<String>) {
        let c = &self.llm.classifier;
        if let Some(p) = &c.provider {
            if self.provider(p).is_none() {
                e.push(format!("llm.classifier.provider : fournisseur inconnu {p}"));
            }
        }
        if !(200..=50_000).contains(&c.max_input_chars) {
            e.push("llm.classifier.max_input_chars hors de 200..=50000".into());
        }
        let mut names = std::collections::BTreeSet::new();
        for r in &self.llm.routes {
            let n = &r.name;
            if n.trim().is_empty() {
                e.push("llm.routes : nom de route vide".into());
            } else if !names.insert(n.clone()) {
                e.push(format!("llm.routes : nom en double « {n} »"));
            }
            if self.provider(&r.provider).is_none() {
                e.push(format!("route {n} : fournisseur inconnu {}", r.provider));
            }
            let dash = |m: &Option<String>| m.as_deref().is_some_and(|m| m.trim_start().starts_with('-'));
            if dash(&r.model) {
                e.push(format!("route {n} : model ne doit pas commencer par « - »"));
            }
            if let Some(rv) = &r.review {
                if self.provider(&rv.provider).is_none() {
                    e.push(format!("route {n} : relecteur inconnu {}", rv.provider));
                }
                if dash(&rv.model) {
                    e.push(format!("route {n} : model du relecteur ne doit pas commencer par « - »"));
                }
            }
            if let Some(a) = &r.action {
                if ActionKind::parse(a).is_none() {
                    e.push(format!("route {n} : action inconnue {a}"));
                }
            }
            let w = &r.when;
            for k in w.kind.iter().flat_map(|v| v.as_slice()) {
                if DocKind::parse(k).is_none() {
                    e.push(format!("route {n} : kind inconnu {k}"));
                }
            }
            for s in w.sensitivity.iter().flat_map(|v| v.as_slice()) {
                if !sensitivity_ok(s) {
                    e.push(format!("route {n} : sensibilité inconnue {s}"));
                }
            }
            for l in w.length.iter().flat_map(|v| v.as_slice()) {
                if LengthClass::parse(l).is_none() {
                    e.push(format!("route {n} : length inconnue {l}"));
                }
            }
            for l in w.lang.iter().flat_map(|v| v.as_slice()) {
                if !is_valid_lang(l) {
                    e.push(format!("route {n} : lang invalide {l}"));
                }
            }
        }
        let bad = |a: &Option<String>| a.as_deref().is_some_and(|a| ActionKind::parse(a).is_none());
        for w in &self.watchers {
            if bad(&w.write_action) {
                e.push(format!("watcher {} : write_action inconnue", w.id));
            }
        }
        for r in &self.routing.rules {
            if bad(&r.write_action) {
                e.push(format!("règle {} : write_action inconnue", r.pattern));
            }
        }
    }
}
