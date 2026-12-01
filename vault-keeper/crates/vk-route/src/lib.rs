//! Étape `Route` : **règles déterministes d'abord** (gratuites, prévisibles),
//! LLM seulement si aucune règle ne tranche (décision `NeedsLlm`, résolue par
//! l'étape `Distill` qui choisit le dossier parmi la liste autorisée).

pub mod classify;

use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};
use vk_config::{Profile, RoutingRule};
use vk_types::{VkError, VkResult};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "decision")]
pub enum RouteDecision {
    /// Destination connue : coffre + dossier (+ type de note).
    Route { vault: String, folder: String, note_type: Option<String>, rule: String },
    /// Ignorer (ex. images sans OCR).
    Skip { reason: String },
    /// Inbox du coffre, sans LLM.
    Inbox { vault: String, reason: String },
    /// Archivage brut seulement (pas de note dérivée).
    ArchiveOnly { vault: String },
    /// Aucune règle : le LLM choisira le dossier.
    NeedsLlm { vault: String },
}

pub struct Router {
    rules: Vec<(Regex, RoutingRule)>,
}

/// Contexte d'une décision.
pub struct RouteInput<'a> {
    pub file_name: &'a str,
    /// Début du texte converti (pour les règles `on = "content"`).
    pub text_head: &'a str,
    /// Coffre par défaut (watcher ou drop).
    pub vault: &'a str,
    /// Dossier imposé par le watcher.
    pub forced_folder: Option<&'a str>,
    /// LLM autorisé pour ce job (politique + sensibilité + pause).
    pub llm_allowed: bool,
}

impl Router {
    pub fn new(profile: &Profile) -> VkResult<Self> {
        let mut rules = vec![];
        for r in &profile.routing.rules {
            let re = RegexBuilder::new(&r.pattern)
                .case_insensitive(true)
                .size_limit(1 << 20) // pas de regex géante (ReDoS impossible avec `regex`, mais on borne la mémoire)
                .build()
                .map_err(|e| VkError::Config(format!("règle {} : {e}", r.pattern)))?;
            rules.push((re, r.clone()));
        }
        Ok(Self { rules })
    }

    pub fn decide(&self, profile: &Profile, input: &RouteInput<'_>) -> RouteDecision {
        let inbox = |reason: &str| RouteDecision::Inbox { vault: input.vault.to_string(), reason: reason.into() };
        if let Some(folder) = input.forced_folder {
            return RouteDecision::Route {
                vault: input.vault.into(),
                folder: folder.into(),
                note_type: profile.vault(input.vault).and_then(|v| v.folders.get(folder)).and_then(|f| f.default_type.clone()),
                rule: "watcher.folder".into(),
            };
        }
        let head: String = input.text_head.chars().take(4000).collect();
        for (re, r) in &self.rules {
            let hay = if r.on == "content" { head.as_str() } else { input.file_name };
            if !re.is_match(hay) {
                continue;
            }
            return match r.action.as_str() {
                "skip" => RouteDecision::Skip { reason: format!("règle {}", r.pattern) },
                "inbox" => RouteDecision::Inbox {
                    vault: r.vault.clone().unwrap_or_else(|| input.vault.into()),
                    reason: format!("règle {}", r.pattern),
                },
                "archive_only" => RouteDecision::ArchiveOnly { vault: r.vault.clone().unwrap_or_else(|| input.vault.into()) },
                _ => {
                    let vault = r.vault.clone().unwrap_or_else(|| input.vault.into());
                    let folder = r.folder.clone().unwrap_or_default();
                    let note_type = r
                        .note_type
                        .clone()
                        .or_else(|| profile.vault(&vault).and_then(|v| v.folders.get(&folder)).and_then(|f| f.default_type.clone()));
                    RouteDecision::Route { vault, folder, note_type, rule: r.pattern.clone() }
                }
            };
        }
        if input.llm_allowed {
            RouteDecision::NeedsLlm { vault: input.vault.into() }
        } else {
            inbox("aucune règle et LLM indisponible (pause, politique ou sensibilité)")
        }
    }

    /// Indique si un fichier peut être ignoré **avant** conversion d'après son nom seul.
    ///
    /// Respecte strictement l'ordre des règles et le dossier forcé :
    /// * si `forced_folder` est `true`, le watcher impose une destination ⇒ `None` ;
    /// * dès qu'une règle `on = "content"` est rencontrée, retourne `None` (elle
    ///   pourrait correspondre après conversion et prime sur les règles suivantes) ;
    /// * dès qu'une règle `on = "name"` correspond : `Some(reason)` si `action == "skip"`,
    ///   sinon `None` (une règle non-skip antérieure prend le dessus).
    pub fn early_skip_on_name(&self, file_name: &str, forced_folder: bool) -> Option<String> {
        if forced_folder {
            return None;
        }
        for (re, r) in &self.rules {
            if r.on == "content" {
                return None;
            }
            if r.on == "name" && re.is_match(file_name) {
                return if r.action == "skip" { Some(format!("règle {}", r.pattern)) } else { None };
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile() -> Profile {
        Profile::parse(
            r##"
version = 1
[[vaults]]
id = "main"
path = "/tmp/x"
  [vaults.folders."01-Cours"]
  default_type = "fiche"
  [vaults.folders."04-Administratif"]
  sensitivity = "secret"
[[vaults]]
id = "dev"
path = "/tmp/y"
  [vaults.folders."03-Runbooks"]
[[routing.rules]]
pattern = "\\.(png|jpe?g)$"
action = "skip"
[[routing.rules]]
pattern = "(facture|invoice)"
action = "route"
vault = "main"
folder = "04-Administratif"
[[routing.rules]]
pattern = "^# Runbook"
on = "content"
action = "route"
vault = "dev"
folder = "03-Runbooks"
note_type = "runbook"
[[routing.rules]]
pattern = "brouillon"
action = "inbox"
"##,
        )
        .unwrap()
    }

    fn input<'a>(name: &'a str, head: &'a str, llm: bool) -> RouteInput<'a> {
        RouteInput { file_name: name, text_head: head, vault: "main", forced_folder: None, llm_allowed: llm }
    }

    #[test]
    fn first_rule_wins_and_is_case_insensitive() {
        let p = profile();
        let r = Router::new(&p).unwrap();
        assert!(matches!(r.decide(&p, &input("scan.JPG", "", true)), RouteDecision::Skip { .. }));
        match r.decide(&p, &input("FACTURE-EDF.pdf", "", true)) {
            RouteDecision::Route { vault, folder, .. } => assert_eq!((vault.as_str(), folder.as_str()), ("main", "04-Administratif")),
            d => panic!("{d:?}"),
        }
    }

    #[test]
    fn content_rules_and_note_type() {
        let p = profile();
        let r = Router::new(&p).unwrap();
        match r.decide(&p, &input("x.md", "# Runbook : redis", true)) {
            RouteDecision::Route { vault, note_type, .. } => {
                assert_eq!(vault, "dev");
                assert_eq!(note_type.as_deref(), Some("runbook"));
            }
            d => panic!("{d:?}"),
        }
    }

    #[test]
    fn fallback_llm_or_inbox() {
        let p = profile();
        let r = Router::new(&p).unwrap();
        assert!(matches!(r.decide(&p, &input("notes.md", "bla", true)), RouteDecision::NeedsLlm { .. }));
        assert!(matches!(r.decide(&p, &input("notes.md", "bla", false)), RouteDecision::Inbox { .. }));
        assert!(matches!(r.decide(&p, &input("brouillon.md", "", true)), RouteDecision::Inbox { .. }));
    }

    #[test]
    fn forced_folder_from_watcher() {
        let p = profile();
        let r = Router::new(&p).unwrap();
        let mut i = input("x.pdf", "", true);
        i.forced_folder = Some("01-Cours");
        match r.decide(&p, &i) {
            RouteDecision::Route { note_type, .. } => assert_eq!(note_type.as_deref(), Some("fiche")),
            d => panic!("{d:?}"),
        }
    }

    #[test]
    fn early_skip_when_skip_is_first() {
        let p = profile();
        let r = Router::new(&p).unwrap();
        let reason = r.early_skip_on_name("photo.JPG", false).expect("skip attendu");
        assert!(reason.contains("png|jpe?g"), "{reason}");
        assert!(r.early_skip_on_name("notes.pdf", false).is_none());
    }

    #[test]
    fn early_skip_respects_forced_folder() {
        let p = profile();
        let r = Router::new(&p).unwrap();
        assert!(r.early_skip_on_name("photo.JPG", true).is_none());
    }

    #[test]
    fn early_skip_respects_earlier_route_rule() {
        let p = Profile::parse(
            r##"
version = 2
[[vaults]]
id = "main"
path = "/tmp/x"
  [vaults.folders."04-Administratif"]
[[routing.rules]]
pattern = "facture"
action = "route"
vault = "main"
folder = "04-Administratif"
[[routing.rules]]
pattern = "\\.jpg$"
action = "skip"
"##,
        )
        .unwrap();
        let r = Router::new(&p).unwrap();
        // Correspond d'abord à la règle `route` : ne doit PAS être ignoré.
        assert!(r.early_skip_on_name("facture-2026.jpg", false).is_none());
        // Ne correspond pas à `route`, atteint `skip` : ignoré.
        assert!(r.early_skip_on_name("vacances.jpg", false).is_some());
    }

    #[test]
    fn early_skip_stops_at_earlier_content_rule() {
        let p = Profile::parse(
            r##"
version = 2
[[vaults]]
id = "main"
path = "/tmp/x"
  [vaults.folders."01-Cours"]
[[routing.rules]]
pattern = "^# Important"
on = "content"
action = "route"
vault = "main"
folder = "01-Cours"
[[routing.rules]]
pattern = "\\.md$"
action = "skip"
"##,
        )
        .unwrap();
        let r = Router::new(&p).unwrap();
        // Une règle `on = "content"` précède la règle `skip` : impossible de trancher avant conversion.
        assert!(r.early_skip_on_name("notes.md", false).is_none());
    }
}
