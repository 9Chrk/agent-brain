//! Import de `kb/config.json` (pipeline Python de ce dépôt) vers `Profile`.
//! Utilisé par `vk import-kb-config`.

use crate::*;

/// Convertit le JSON de `kb` en profil. Les éléments non transposables sont
/// renvoyés dans la liste d'avertissements (jamais silencieusement perdus).
pub fn from_kb_json(text: &str) -> VkResult<(Profile, Vec<String>)> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| VkError::Config(format!("JSON kb invalide : {e}")))?;
    let mut warns = vec![];
    let mut p = Profile::default();

    if let Some(vaults) = v.get("vaults").and_then(|x| x.as_object()) {
        for (name, cfg) in vaults {
            let id: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect();
            let mut vc = VaultCfg {
                id: id.clone(),
                path: cfg.get("path").and_then(|x| x.as_str()).unwrap_or_default().to_string(),
                archive_dir: d_archive(),
                inbox_dir: d_inbox(),
                sensitivity: Sensitivity::Private,
                policy: ReviewPolicy::Review,
                auto_threshold: 0.8,
                git_snapshot: false,
                git_backup: false,
                git_push: false,
                folders: BTreeMap::new(),
            };
            match cfg.get("folders").and_then(|x| x.as_object()) {
                Some(folders) => {
                    for (fname, f) in folders {
                        let lower = fname.to_lowercase();
                        // Heuristique : l'administratif et la santé ne quittent pas la machine.
                        let sens = if lower.contains("administratif") || lower.contains("sante") || lower.contains("santé") {
                            Some(Sensitivity::Secret)
                        } else {
                            None
                        };
                        vc.folders.insert(
                            fname.clone(),
                            FolderCfg {
                                color: f.get("color").and_then(|x| x.as_str()).map(String::from),
                                default_type: f.get("default_type").and_then(|x| x.as_str()).map(String::from),
                                sensitivity: sens,
                                desc: f.get("desc").and_then(|x| x.as_str()).map(String::from),
                            },
                        );
                    }
                }
                None => warns.push(format!(
                    "{name} : arborescence libre dans kb (pas de `folders`) → seul l'inbox est autorisé, ajoutez vos dossiers"
                )),
            }
            p.vaults.push(vc);
        }
    }

    if let Some(rules) = v.pointer("/routing/rules").and_then(|x| x.as_array()) {
        for r in rules {
            let pattern = r.get("pattern").and_then(|x| x.as_str()).unwrap_or_default().to_string();
            let action = r.get("action").and_then(|x| x.as_str()).unwrap_or_default();
            let (action, vault, folder) = match action {
                "route" => (
                    "route",
                    r.get("vault")
                        .and_then(|x| x.as_str())
                        .map(|s| s.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect()),
                    r.get("folder").and_then(|x| x.as_str()).map(String::from),
                ),
                "skip" => ("skip", None, None),
                other => {
                    warns.push(format!("règle « {pattern} » : action kb `{other}` sans équivalent → ignorée"));
                    continue;
                }
            };
            p.routing.rules.push(RoutingRule {
                pattern: format!("(?i){pattern}"),
                on: "name".into(),
                action: action.into(),
                vault,
                folder,
                note_type: None,
                write_action: None,
            });
        }
    }
    if let Some(inbox) = v.pointer("/routing/inbox_dir").and_then(|x| x.as_str()) {
        if let Some(first) = p.vaults.first() {
            p.watchers.push(WatcherCfg {
                id: "kb-inbox".into(),
                path: inbox.into(),
                vault: first.id.clone(),
                pipeline: d_pipeline(),
                policy: None,
                sensitivity: None,
                folder: None,
                write_action: None,
                include: d_include(),
                exclude: vec![".*".into(), "*.tmp".into()],
                paused: false,
            });
            warns.push(format!("inbox kb ({inbox}) → watcher `kb-inbox` vers le coffre {} (à vérifier)", first.id));
        }
    }
    if let Some(cap) = v.get("capture") {
        import_capture(&mut p, cap);
        if cap.get("backend").and_then(|x| x.as_str()) == Some("ollama") {
            p.providers.push(ProviderCfg {
                id: "ollama".into(),
                kind: ProviderKind::Local,
                flavor: Some("ollama".into()),
                base_url: Some("http://127.0.0.1:11434".into()),
                model_fast: cap.get("ollama_model").and_then(|x| x.as_str()).map(String::from),
                model_smart: None,
                command: None,
                adapter: None,
                budget: None,
                timeout_s: cap.get("timeout_s").and_then(|x| x.as_u64()).unwrap_or(120),
                enabled: true,
                priority: 100,
            });
            p.llm.policy = LlmPolicy::LocalOnly;
            for t in ["classify", "distill", "recap"] {
                p.llm.routing.insert(t.into(), "ollama".into());
            }
        }
    }
    if let Some(sr) = v.get("secrets_regex").and_then(|x| x.as_array()) {
        // Les motifs intégrés de vk-ingest couvrent déjà ceux de kb ; on garde les autres.
        for s in sr.iter().filter_map(|x| x.as_str()) {
            if regex::Regex::new(s).is_ok() {
                p.redact.extra_patterns.push(s.to_string());
            }
        }
    }
    let errs = p.validate();
    if !errs.is_empty() {
        return Err(VkError::Config(format!("profil importé invalide : {}", errs.join(" ; "))));
    }
    Ok((p, warns))
}

/// Seuils de `capture.*` + coffres de mémoire (`AgentMemory` / `PersonalVault` s'ils existent).
fn import_capture(p: &mut Profile, cap: &serde_json::Value) {
    let num = |k: &str| cap.get(k).and_then(|x| x.as_u64()).map(|n| n as usize);
    let has = |id: &str| p.vaults.iter().any(|v| v.id == id);
    let (mem, prefs) = (has("AgentMemory"), has("PersonalVault"));
    let c = &mut p.capture;
    if let Some(b) = cap.get("enabled").and_then(|x| x.as_bool()) {
        c.enabled = b;
    }
    c.min_new_user_turns = num("min_new_user_turns").unwrap_or(c.min_new_user_turns);
    c.min_new_chars = num("min_new_chars").unwrap_or(c.min_new_chars);
    c.recap_min_user_turns = num("recap_min_user_turns").unwrap_or(c.recap_min_user_turns);
    c.max_transcript_chars = num("max_transcript_chars").unwrap_or(c.max_transcript_chars);
    if let Some(f) = cap.get("min_confidence").and_then(|x| x.as_f64()) {
        c.min_confidence = f as f32;
    }
    if let Some(m) = cap.get("milestone_patterns").and_then(|x| x.as_array()) {
        c.milestone_patterns = m.iter().filter_map(|x| x.as_str()).map(String::from).collect();
    }
    if mem {
        c.vault = Some("AgentMemory".into());
    }
    if prefs {
        c.prefs_vault = Some("PersonalVault".into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_minimal_kb() {
        let j = r##"{
          "vaults": {
            "PersonalVault": {"path": "~/Obsidian/PersonalVault", "folders": {
               "01-Cours": {"color": "#38bdf8", "default_type": "fiche"},
               "04-Administratif": {"color": "#f87171"}
            }},
            "ULBVault": {"path": "~/Obsidian/ULB"},
            "AgentMemory": {"path": "~/Obsidian/AgentMemory"}
          },
          "routing": {"inbox_dir": "~/Inbox-Obsidian", "rules": [
             {"pattern": "facture", "action": "route", "vault": "PersonalVault", "folder": "04-Administratif"},
             {"pattern": "\\.png$", "action": "skip"},
             {"pattern": "x", "action": "import-chatgpt"}
          ]},
          "capture": {"backend": "ollama", "ollama_model": "qwen2.5:7b", "min_new_user_turns": 5, "min_new_chars": 4000,
                      "milestone_patterns": ["git tag"], "max_transcript_chars": 9000},
          "secrets_regex": ["AKIA[0-9A-Z]{16}"]
        }"##;
        let (p, warns) = from_kb_json(j).unwrap();
        assert_eq!(p.vaults.len(), 3);
        assert_eq!(p.capture.min_new_user_turns, 5);
        assert_eq!(p.capture.min_new_chars, 4000);
        assert_eq!(p.capture.milestone_patterns, vec!["git tag".to_string()]);
        assert_eq!(p.capture.max_transcript_chars, 9000);
        assert_eq!(p.capture.vault.as_deref(), Some("AgentMemory"));
        assert_eq!(p.capture.prefs_vault.as_deref(), Some("PersonalVault"));
        let pv = p.vault("PersonalVault").unwrap();
        assert_eq!(pv.folders["04-Administratif"].sensitivity, Some(Sensitivity::Secret));
        assert_eq!(p.routing.rules.len(), 2);
        assert_eq!(p.llm.policy, LlmPolicy::LocalOnly);
        assert!(warns.iter().any(|w| w.contains("import-chatgpt")));
        assert!(warns.iter().any(|w| w.contains("ULBVault")));
    }
}
