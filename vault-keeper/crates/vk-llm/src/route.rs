//! Routage par contenu (D2) : pur, **aucun réseau**. Choisit fournisseur, modèle,
//! action et relecteur à partir de la [`Classification`] et de `[[llm.routes]]`.

use crate::{select, usable_kind};
use serde::Serialize;
use std::collections::BTreeSet;
use vk_config::{ClassifierMode, LlmPolicy, OneOrMany, Profile, ReviewMode, RouteWhen};
use vk_types::actions::ActionKind;
use vk_types::classify::Classification;
use vk_types::{LlmTask, ProviderKind, Sensitivity, VkResult};

/// Relecteur retenu pour une route.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct Reviewer {
    pub provider: String,
    pub model: Option<String>,
    pub mode: ReviewMode,
}

/// Décision de routage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct RoutePlan {
    /// Nom de la route retenue (`None` = repli `select`).
    pub route: Option<String>,
    pub provider: String,
    pub model: Option<String>,
    pub action: Option<ActionKind>,
    pub reviewer: Option<Reviewer>,
    /// Explications lisibles (routes ignorées, relecteur retiré…).
    pub notes: Vec<String>,
}

fn sens_str(s: Sensitivity) -> &'static str {
    match s {
        Sensitivity::Public => "public",
        Sensitivity::Private => "private",
        Sensitivity::Secret => "secret",
    }
}

fn any_of(cond: &Option<OneOrMany<String>>, value: &str) -> bool {
    cond.as_ref().is_none_or(|c| c.as_slice().iter().any(|v| v.trim().eq_ignore_ascii_case(value)))
}

fn matches(w: &RouteWhen, c: &Classification) -> bool {
    any_of(&w.kind, c.kind.as_str())
        && any_of(&w.lang, &c.lang)
        && any_of(&w.sensitivity, sens_str(c.sensitivity))
        && any_of(&w.length, c.length.as_str())
        && w.has_code.is_none_or(|b| b == c.has_code)
        && w.has_math.is_none_or(|b| b == c.has_math)
}

/// Pourquoi un fournisseur n'est pas utilisable (pour les notes).
fn refusal(profile: &Profile, id: &str, s: Sensitivity, paused: &BTreeSet<String>) -> String {
    let Some(p) = profile.provider(id) else {
        return format!("fournisseur {id} inconnu");
    };
    if profile.llm.policy == LlmPolicy::Off {
        "IA désactivée (llm.policy = off)".into()
    } else if !p.enabled {
        format!("fournisseur {id} désactivé")
    } else if paused.contains(id) {
        format!("fournisseur {id} en pause")
    } else if !p.kind.allows(s) {
        format!("fournisseur cloud refusé pour un contenu {}", sens_str(s))
    } else {
        format!("fournisseur {id} refusé par la politique {:?}", profile.llm.policy)
    }
}

/// Résout la route d'un document classé. Première route correspondante **et**
/// utilisable ; sinon repli sur [`select`] (`Distill`, comportement v0.1).
pub fn resolve(profile: &Profile, c: &Classification, paused: &BTreeSet<String>) -> VkResult<RoutePlan> {
    let mut notes = vec![];
    for r in &profile.llm.routes {
        if !matches(&r.when, c) {
            continue;
        }
        if usable_kind(profile, &r.provider, c.sensitivity, paused).is_none() {
            notes.push(format!("route {} ignorée : {}", r.name, refusal(profile, &r.provider, c.sensitivity, paused)));
            continue;
        }
        let reviewer = r.review.as_ref().and_then(|rv| {
            if usable_kind(profile, &rv.provider, c.sensitivity, paused).is_some() {
                Some(Reviewer { provider: rv.provider.clone(), model: rv.model.clone(), mode: rv.mode })
            } else {
                notes.push(format!("relecteur {} retiré : {}", rv.provider, refusal(profile, &rv.provider, c.sensitivity, paused)));
                None
            }
        });
        return Ok(RoutePlan {
            route: Some(r.name.clone()),
            provider: r.provider.clone(),
            model: r.model.clone(),
            action: r.action.as_deref().and_then(ActionKind::parse),
            reviewer,
            notes,
        });
    }
    let provider = select(profile, LlmTask::Distill, c.sensitivity, paused)?;
    Ok(RoutePlan { route: None, provider, model: None, action: None, reviewer: None, notes })
}

/// Fournisseur du classeur LLM, ou `None` (⇒ heuristique seule).
///
/// * `heuristic` ⇒ `None`.
/// * `auto` ⇒ uniquement un fournisseur **local** (jamais cloud/agent).
/// * `llm` ⇒ `classifier.provider` s'il est utilisable, sinon `select(Classify)`.
pub fn select_classifier(profile: &Profile, sensitivity: Sensitivity, paused: &BTreeSet<String>) -> Option<String> {
    let cfg = &profile.llm.classifier;
    let usable = |id: &str| usable_kind(profile, id, sensitivity, paused);
    match cfg.mode {
        ClassifierMode::Heuristic => None,
        ClassifierMode::Auto => {
            if let Some(id) = cfg.provider.as_deref() {
                if usable(id) == Some(ProviderKind::Local) {
                    return Some(id.to_string());
                }
            }
            profile
                .providers
                .iter()
                .filter(|p| p.kind == ProviderKind::Local && usable(&p.id).is_some())
                .min_by_key(|p| p.priority)
                .map(|p| p.id.clone())
        }
        ClassifierMode::Llm => match cfg.provider.as_deref() {
            Some(id) if usable(id).is_some() => Some(id.to_string()),
            _ => select(profile, LlmTask::Classify, sensitivity, paused).ok(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vk_types::classify::{ClassSource, DocKind, LengthClass};

    fn profile(extra: &str) -> Profile {
        Profile::parse(&format!(
            r#"
version = 2
[[providers]]
id = "local"
kind = "local"
flavor = "ollama"
base_url = "http://127.0.0.1:11434"
model_fast = "m"
[[providers]]
id = "cloud"
kind = "api"
flavor = "anthropic"
model_fast = "c"
[[providers]]
id = "agent"
kind = "agent"
command = "claude"
{extra}
"#
        ))
        .unwrap()
    }

    const ROUTES: &str = r#"
[[llm.routes]]
name = "cours-fr"
when = { kind = ["cours", "article"], lang = "fr", length = ["medium", "long"] }
provider = "cloud"
model = "big"
action = "split"
review = { provider = "agent", mode = "vote" }

[[llm.routes]]
name = "code"
when = { has_code = true }
provider = "local"
action = "tag_link"
"#;

    fn class(kind: DocKind, sens: Sensitivity) -> Classification {
        Classification {
            kind,
            lang: "fr".into(),
            sensitivity: sens,
            length: LengthClass::Long,
            has_code: false,
            has_math: false,
            source: ClassSource::Heuristic,
        }
    }

    fn none() -> BTreeSet<String> {
        BTreeSet::new()
    }

    #[test]
    fn first_matching_route_with_one_or_many() {
        let p = profile(ROUTES);
        let plan = resolve(&p, &class(DocKind::Article, Sensitivity::Private), &none()).unwrap();
        assert_eq!(plan.route.as_deref(), Some("cours-fr"));
        assert_eq!(plan.provider, "cloud");
        assert_eq!(plan.model.as_deref(), Some("big"));
        assert_eq!(plan.action, Some(ActionKind::Split));
        assert_eq!(plan.reviewer.unwrap().provider, "agent");
        // langue différente : la route ne correspond pas ⇒ repli select
        let mut c = class(DocKind::Cours, Sensitivity::Private);
        c.lang = "en".into();
        let plan = resolve(&p, &c, &none()).unwrap();
        assert!(plan.route.is_none() && plan.action.is_none());
        // has_code ⇒ 2e route
        c.has_code = true;
        assert_eq!(resolve(&p, &c, &none()).unwrap().route.as_deref(), Some("code"));
    }

    #[test]
    fn secret_never_goes_to_cloud() {
        let p = profile(ROUTES);
        let plan = resolve(&p, &class(DocKind::Cours, Sensitivity::Secret), &none()).unwrap();
        assert_eq!(plan.provider, "local");
        assert!(plan.route.is_none());
        assert!(plan.notes.iter().any(|n| n.contains("route cours-fr ignorée") && n.contains("secret")), "{:?}", plan.notes);
    }

    #[test]
    fn disabled_or_paused_goes_to_next_route() {
        let mut p = profile(ROUTES);
        let mut c = class(DocKind::Cours, Sensitivity::Private);
        c.has_code = true;
        let paused: BTreeSet<String> = ["cloud".to_string()].into();
        let plan = resolve(&p, &c, &paused).unwrap();
        assert_eq!(plan.route.as_deref(), Some("code"));
        assert!(plan.notes[0].contains("en pause"));
        p.providers.iter_mut().find(|x| x.id == "cloud").unwrap().enabled = false;
        let plan = resolve(&p, &c, &none()).unwrap();
        assert_eq!(plan.route.as_deref(), Some("code"));
        assert!(plan.notes[0].contains("désactivé"));
    }

    #[test]
    fn cloud_reviewer_dropped_on_secret() {
        let p = profile(
            r#"
[[llm.routes]]
name = "r"
provider = "local"
review = { provider = "cloud" }
"#,
        );
        let plan = resolve(&p, &class(DocKind::Notes, Sensitivity::Secret), &none()).unwrap();
        assert_eq!(plan.route.as_deref(), Some("r"));
        assert!(plan.reviewer.is_none());
        assert!(plan.notes.iter().any(|n| n.contains("relecteur cloud retiré")));
        let plan = resolve(&p, &class(DocKind::Notes, Sensitivity::Private), &none()).unwrap();
        assert_eq!(plan.reviewer.unwrap().mode, ReviewMode::Review);
    }

    #[test]
    fn local_only_policy_filters_routes() {
        let p = profile(&format!("[llm]\npolicy = \"local_only\"\n{ROUTES}"));
        let plan = resolve(&p, &class(DocKind::Cours, Sensitivity::Public), &none()).unwrap();
        assert_eq!(plan.provider, "local");
    }

    #[test]
    fn classifier_auto_never_picks_cloud() {
        let mut p = profile("");
        assert_eq!(select_classifier(&p, Sensitivity::Public, &none()).as_deref(), Some("local"));
        // local en pause ⇒ pas de classeur LLM (jamais cloud / agent)
        let paused: BTreeSet<String> = ["local".to_string()].into();
        assert_eq!(select_classifier(&p, Sensitivity::Public, &paused), None);
        // un provider cloud explicitement configuré est ignoré en auto
        p.llm.classifier.provider = Some("cloud".into());
        assert_eq!(select_classifier(&p, Sensitivity::Public, &none()).as_deref(), Some("local"));
        p.llm.classifier.mode = ClassifierMode::Heuristic;
        assert_eq!(select_classifier(&p, Sensitivity::Public, &none()), None);
    }

    #[test]
    fn classifier_llm_mode() {
        let mut p = profile("");
        p.llm.classifier.mode = ClassifierMode::Llm;
        p.llm.classifier.provider = Some("cloud".into());
        assert_eq!(select_classifier(&p, Sensitivity::Public, &none()).as_deref(), Some("cloud"));
        // secret : le cloud n'est pas utilisable ⇒ repli select ⇒ local
        assert_eq!(select_classifier(&p, Sensitivity::Secret, &none()).as_deref(), Some("local"));
    }
}
