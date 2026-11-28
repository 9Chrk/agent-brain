//! Import de `kb/config.json` (pipeline Python de ce dépôt) vers `Profile` :
//! **la** migration officielle (`vk import-kb-config`).
//!
//! Tout ce qui peut être transposé l'est ; le reste est renvoyé dans les
//! avertissements (jamais silencieusement perdu). Tableau de correspondance :
//!
//! | `kb/config.json`                         | `profile.toml`                                   |
//! |------------------------------------------|--------------------------------------------------|
//! | `vaults.<id>.path`                       | `[[vaults]] path`                                |
//! | `vaults.<id>.role`                       | `desc`                                           |
//! | `vaults.<id>.gardened`                   | `gardened`                                       |
//! | `vaults.<id>.folders.<d>.{color,default_type,desc}` | `[vaults.folders.<d>]`                |
//! | `vaults.<id>.graph_groups`               | `[[vaults.graph_groups]] query, color`           |
//! | coffre sans `folders` (ex. ULBVault)     | dossiers racine existants sur disque (+ avertissement) |
//! | `graph.extra_groups` / `graph.palette`   | `[graph]`                                        |
//! | `note_types.<t>.required`                | `[note_types.<t>] required`                      |
//! | `routing.rules` `route` / `skip`         | `[[routing.rules]]`                              |
//! | `routing.rules` `import-chatgpt`         | rien : géré par le convertisseur d'export (vk-ingest) |
//! | `routing.inbox_dir`                      | watcher `kb-inbox`                               |
//! | `capture.backend = ollama`               | fournisseur `ollama` + politique `local_only`    |
//! | `capture.*` (seuils, jalons…)            | mappé dans `capture` (lot F)                     |
//! | `secrets_regex`                          | `redact.extra_patterns` (motifs rejetés → avertissement) |

use crate::*;

/// Résultat complet d'un import.
#[derive(Debug, Clone)]
pub struct KbImport {
    pub profile: Profile,
    /// Éléments non transposables ou à vérifier.
    pub warnings: Vec<String>,
    /// Informations (transposé autrement, rien à faire).
    pub notes: Vec<String>,
}

fn clean_id(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect()
}

fn warn_unknown(obj: &serde_json::Map<String, serde_json::Value>, known: &[&str], ctx: &str, warns: &mut Vec<String>) {
    for k in obj.keys().filter(|k| !k.starts_with('_') && !known.contains(&k.as_str())) {
        warns.push(format!("{ctx} : clé kb `{k}` sans équivalent → ignorée"));
    }
}

fn groups(v: Option<&serde_json::Value>, ctx: &str, warns: &mut Vec<String>) -> Vec<GraphGroup> {
    let mut out = vec![];
    for g in v.and_then(|x| x.as_array()).into_iter().flatten() {
        match (g.get("query").and_then(|x| x.as_str()), g.get("color").and_then(|x| x.as_str())) {
            (Some(q), Some(c)) => out.push(GraphGroup { query: q.into(), color: c.into() }),
            _ => warns.push(format!("{ctx} : groupe de graphe incomplet (query + color requis) → ignoré")),
        }
    }
    out
}

/// Dossiers racine non cachés d'un coffre existant sur disque (triés).
fn discover_folders(path: &str) -> Option<Vec<String>> {
    let root = expand_home(path);
    let rd = std::fs::read_dir(&root).ok()?;
    let mut v: Vec<String> = rd
        .flatten()
        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| !n.starts_with('.') && vk_types::distill::is_safe_relative(n) && !n.contains('/'))
        .collect();
    v.sort();
    Some(v)
}

/// Convertit le JSON de `kb` en profil. Les éléments non transposables sont
/// renvoyés dans la liste d'avertissements (jamais silencieusement perdus).
pub fn from_kb_json(text: &str) -> VkResult<(Profile, Vec<String>)> {
    let r = from_kb_json_report(text)?;
    Ok((r.profile, r.warnings))
}

/// Comme [`from_kb_json`], avec en plus les informations (`notes`).
pub fn from_kb_json_report(text: &str) -> VkResult<KbImport> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| VkError::Config(format!("JSON kb invalide : {e}")))?;
    let mut warns = vec![];
    let mut notes = vec![];
    let mut p = Profile::default();

    if let Some(top) = v.as_object() {
        warn_unknown(top, &["vaults", "graph", "note_types", "routing", "capture", "secrets_regex"], "kb", &mut warns);
    }

    if let Some(vaults) = v.get("vaults").and_then(|x| x.as_object()) {
        for (name, cfg) in vaults {
            if let Some(o) = cfg.as_object() {
                warn_unknown(o, &["path", "role", "gardened", "folders", "graph_groups"], name, &mut warns);
            }
            let id = clean_id(name);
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
                desc: cfg.get("role").and_then(|x| x.as_str()).map(String::from),
                // `kb` : `gardened` absent = faux.
                gardened: cfg.get("gardened").and_then(|x| x.as_bool()).unwrap_or(false),
                folders: BTreeMap::new(),
                graph_groups: groups(cfg.get("graph_groups"), name, &mut warns),
                llm_policy: None,
                llm_routing: BTreeMap::new(),
                note_types: BTreeMap::new(),
            };
            match cfg.get("folders").and_then(|x| x.as_object()) {
                Some(folders) => {
                    for (fname, f) in folders {
                        if let Some(o) = f.as_object() {
                            warn_unknown(o, &["color", "default_type", "desc"], &format!("{name}/{fname}"), &mut warns);
                        }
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
                None => match discover_folders(&vc.path) {
                    Some(found) => {
                        for d in &found {
                            vc.folders.insert(d.clone(), FolderCfg::default());
                        }
                        // L'index racine (MOC) est écrit par la synchro de cours : toujours autorisé.
                        vc.folders.entry("00-Index".into()).or_insert_with(|| FolderCfg {
                            desc: Some("Index (MOC racine)".into()),
                            ..Default::default()
                        });
                        warns.push(format!(
                            "{name} : arborescence libre dans kb (pas de `folders`) → dossiers racine existants autorisés ({}) ; \
                             ajoutez les nouveaux dossiers à la main",
                            found.join(", ")
                        ));
                    }
                    None => warns.push(format!(
                        "{name} : arborescence libre dans kb (pas de `folders`) et chemin introuvable → seul l'inbox est autorisé, ajoutez vos dossiers"
                    )),
                },
            }
            p.vaults.push(vc);
        }
    }

    if let Some(g) = v.get("graph") {
        if let Some(o) = g.as_object() {
            warn_unknown(o, &["extra_groups", "palette"], "graph", &mut warns);
        }
        p.graph.extra_groups = groups(g.get("extra_groups"), "graph.extra_groups", &mut warns);
        p.graph.palette =
            g.get("palette").and_then(|x| x.as_array()).into_iter().flatten().filter_map(|c| c.as_str().map(String::from)).collect();
    }

    if let Some(nt) = v.get("note_types").and_then(|x| x.as_object()) {
        for (ty, t) in nt.iter().filter(|(k, _)| !k.starts_with('_')) {
            match t.get("required").and_then(|x| x.as_array()) {
                Some(req) => {
                    let required = req.iter().filter_map(|f| f.as_str().map(String::from)).collect();
                    p.note_types.insert(ty.clone(), NoteTypeCfg { required });
                }
                None => warns.push(format!("note_types.{ty} : pas de `required` → ignoré")),
            }
        }
    }

    if let Some(rules) = v.pointer("/routing/rules").and_then(|x| x.as_array()) {
        for r in rules {
            let pattern = r.get("pattern").and_then(|x| x.as_str()).unwrap_or_default().to_string();
            let action = r.get("action").and_then(|x| x.as_str()).unwrap_or_default();
            let (action, vault, folder) = match action {
                "route" => (
                    "route",
                    r.get("vault").and_then(|x| x.as_str()).map(clean_id),
                    r.get("folder").and_then(|x| x.as_str()).map(String::from),
                ),
                "skip" => ("skip", None, None),
                "import-chatgpt" => {
                    // Le convertisseur d'export (vk-ingest, `ChatExportConverter`) reconnaît
                    // `conversations.json` et les zip ChatGPT/Claude **par leur contenu** ; chaque
                    // conversation devient un job. Aucune règle n'est nécessaire.
                    notes.push(format!(
                        "règle « {pattern} » : `import-chatgpt` géré nativement par le convertisseur d'export de vk-ingest (une note par conversation)"
                    ));
                    continue;
                }
                other => {
                    warns.push(format!("règle « {pattern} » : action kb `{other}` sans équivalent → ignorée"));
                    continue;
                }
            };
            let full = format!("(?i){pattern}");
            if regex::Regex::new(&full).is_err() {
                warns.push(format!("règle « {pattern} » : regex rejetée par le moteur Rust → ignorée"));
                continue;
            }
            p.routing.rules.push(RoutingRule {
                pattern: full,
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
        let target_id = p
            .vault("PersonalVault")
            .or_else(|| p.vaults.iter().find(|v| v.id != "AgentMemory"))
            .or_else(|| p.vaults.first())
            .map(|v| v.id.clone());
        if let Some(vid) = target_id {
            if p.default_vault.is_none() && p.vault("PersonalVault").is_some() {
                p.default_vault = Some("PersonalVault".into());
            }
            p.watchers.push(WatcherCfg {
                id: "kb-inbox".into(),
                path: inbox.into(),
                vault: vid.clone(),
                pipeline: d_pipeline(),
                policy: None,
                sensitivity: None,
                folder: None,
                write_action: None,
                include: d_include(),
                exclude: vec![".*".into(), "*.tmp".into(), "_traite/**".into(), "_ignore/**".into(), "LISEZ-MOI.txt".into()],
                paused: false,
                mirror: false,
            });
            warns.push(format!("inbox kb ({inbox}) → watcher `kb-inbox` vers le coffre {vid} (à vérifier)"));
        }
    }
    if let Some(cap) = v.get("capture") {
        import_capture(&mut p, cap, &mut notes);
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
        // Les motifs intégrés de vk-ingest couvrent déjà les plus courants ; on garde tous ceux de kb.
        let mut rejected = vec![];
        for s in sr.iter().filter_map(|x| x.as_str()) {
            if regex::Regex::new(s).is_ok() {
                p.redact.extra_patterns.push(s.to_string());
            } else {
                rejected.push(s.to_string());
            }
        }
        if !rejected.is_empty() {
            warns.push(format!(
                "secrets_regex : {} motif(s) rejeté(s) par le moteur regex Rust (syntaxe Python non supportée) → à réécrire : {}",
                rejected.len(),
                rejected.join(" ; ")
            ));
        }
    }
    let errs = p.validate();
    if !errs.is_empty() {
        return Err(VkError::Config(format!("profil importé invalide : {}", errs.join(" ; "))));
    }
    Ok(KbImport { profile: p, warnings: warns, notes })
}

/// Seuils de `capture.*` + coffres de mémoire (`AgentMemory` / `PersonalVault` s'ils existent).
fn import_capture(p: &mut Profile, cap: &serde_json::Value, notes: &mut Vec<String>) {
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
        notes.push(format!(
            "capture.min_confidence ({f}) importé mais inutilisé : vk filtre les faits par `status` (confirmed / hypothesis), les hypothèses vont dans 00-Inbox/a-valider"
        ));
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
            "ULBVault": {"path": "~/Obsidian/ULB-inexistant"},
            "AgentMemory": {"path": "~/Obsidian/AgentMemory"}
          },
          "routing": {"inbox_dir": "~/Inbox-Obsidian", "rules": [
             {"pattern": "facture", "action": "route", "vault": "PersonalVault", "folder": "04-Administratif"},
             {"pattern": "\\.png$", "action": "skip"},
             {"pattern": "x", "action": "import-chatgpt"},
             {"pattern": "y", "action": "inconnue"}
          ]},
          "capture": {"backend": "ollama", "ollama_model": "qwen2.5:7b", "min_new_user_turns": 5, "min_new_chars": 4000,
                      "milestone_patterns": ["git tag"], "max_transcript_chars": 9000, "min_confidence": 0.6},
          "secrets_regex": ["AKIA[0-9A-Z]{16}", "(?<=a)b"]
        }"##;
        let r = from_kb_json_report(j).unwrap();
        let (p, warns) = (&r.profile, &r.warnings);
        assert_eq!(p.vaults.len(), 3);
        assert_eq!(p.capture.min_new_user_turns, 5);
        assert_eq!(p.capture.min_new_chars, 4000);
        assert_eq!(p.capture.milestone_patterns, vec!["git tag".to_string()]);
        assert_eq!(p.capture.max_transcript_chars, 9000);
        assert!(r.notes.iter().any(|n| n.contains("min_confidence") && n.contains("status")), "min_confidence : info, pas avertissement");
        assert!(!warns.iter().any(|w| w.contains("min_confidence")));
        assert_eq!(p.capture.vault.as_deref(), Some("AgentMemory"));
        assert_eq!(p.capture.prefs_vault.as_deref(), Some("PersonalVault"));
        let pv = p.vault("PersonalVault").unwrap();
        assert_eq!(pv.folders["04-Administratif"].sensitivity, Some(Sensitivity::Secret));
        assert_eq!(p.routing.rules.len(), 2);
        assert_eq!(p.llm.policy, LlmPolicy::LocalOnly);
        assert!(r.notes.iter().any(|w| w.contains("import-chatgpt")), "import-chatgpt = info, pas avertissement");
        assert!(!warns.iter().any(|w| w.contains("import-chatgpt")));
        assert!(warns.iter().any(|w| w.contains("`inconnue`")));
        assert!(warns.iter().any(|w| w.contains("ULBVault")));
        assert!(warns.iter().any(|w| w.contains("secrets_regex") && w.contains("(?<=a)b")), "{warns:?}");
        assert_eq!(p.redact.extra_patterns, vec!["AKIA[0-9A-Z]{16}".to_string()]);
    }

    #[test]
    fn free_vault_discovers_existing_root_dirs() {
        let d = tempfile::tempdir().unwrap();
        for n in ["BA1", "BA2", ".git", "00-Index"] {
            std::fs::create_dir_all(d.path().join(n)).unwrap();
        }
        std::fs::write(d.path().join("note.md"), "x").unwrap();
        let j = format!(r#"{{"vaults": {{"ULB": {{"path": {:?}, "gardened": false}}}}}}"#, d.path().to_string_lossy());
        let (p, warns) = from_kb_json(&j).unwrap();
        let v = p.vault("ULB").unwrap();
        let keys: Vec<&String> = v.folders.keys().collect();
        assert_eq!(keys, vec!["00-Index", "BA1", "BA2"]);
        assert!(!v.gardened);
        assert!(warns.iter().any(|w| w.contains("BA1") && w.contains("ULB")));
    }

    #[test]
    fn maps_graph_note_types_and_vault_meta() {
        let j = r##"{
          "vaults": {"A": {"path": "/tmp/a", "role": "Mémoire", "gardened": true,
             "graph_groups": [{"query": "path:X", "color": "#f8fafc"}],
             "folders": {"01": {"color": "#ffffff", "desc": "d"}}}},
          "graph": {"extra_groups": [{"query": "tag:#t", "color": "#fde047"}], "palette": ["#22d3ee", "#e879f9"]},
          "note_types": {"_doc": "x", "default": {"required": ["title"]}, "session": {"required": ["title", "source"]}}
        }"##;
        let (p, warns) = from_kb_json(j).unwrap();
        assert!(warns.is_empty(), "{warns:?}");
        let a = p.vault("A").unwrap();
        assert_eq!(a.desc.as_deref(), Some("Mémoire"));
        assert!(a.gardened);
        assert_eq!(a.graph_groups, vec![GraphGroup { query: "path:X".into(), color: "#f8fafc".into() }]);
        assert_eq!(p.graph.palette.len(), 2);
        assert_eq!(p.graph.extra_groups[0].query, "tag:#t");
        assert_eq!(p.required_fields("session"), vec!["title", "source"]);
        assert_eq!(p.required_fields("fiche"), vec!["title"], "repli sur default");
        // Aller-retour TOML.
        assert_eq!(Profile::parse(&p.to_toml().unwrap()).unwrap(), p);
    }

    /// Le vrai `legacy/kb/config.json` du dépôt : tout doit être présent après import.
    #[test]
    fn imports_the_real_kb_config() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../legacy/kb/config.json");
        let text = std::fs::read_to_string(path).expect("legacy/kb/config.json");
        let kb: serde_json::Value = serde_json::from_str(&text).unwrap();
        let r = from_kb_json_report(&text).unwrap();
        let p = &r.profile;

        // Coffres, dossiers, couleurs, types par défaut, descriptions.
        for (name, vcfg) in kb["vaults"].as_object().unwrap() {
            let v = p.vault(name).unwrap_or_else(|| panic!("coffre {name} manquant"));
            assert_eq!(v.path, vcfg["path"].as_str().unwrap());
            assert_eq!(v.desc.as_deref(), vcfg["role"].as_str());
            assert_eq!(v.gardened, vcfg["gardened"].as_bool().unwrap());
            for (f, fc) in vcfg.get("folders").and_then(|x| x.as_object()).into_iter().flatten() {
                let got = v.folders.get(f).unwrap_or_else(|| panic!("{name}/{f} manquant"));
                assert_eq!(got.color.as_deref(), fc["color"].as_str(), "{name}/{f} couleur");
                assert_eq!(got.default_type.as_deref(), fc["default_type"].as_str(), "{name}/{f} type");
                assert_eq!(got.desc.as_deref(), fc["desc"].as_str(), "{name}/{f} desc");
            }
            let want: Vec<(&str, &str)> = vcfg
                .get("graph_groups")
                .and_then(|x| x.as_array())
                .into_iter()
                .flatten()
                .map(|g| (g["query"].as_str().unwrap(), g["color"].as_str().unwrap()))
                .collect();
            let got: Vec<(&str, &str)> = v.graph_groups.iter().map(|g| (g.query.as_str(), g.color.as_str())).collect();
            assert_eq!(got, want, "{name} graph_groups (ordre compris)");
        }
        assert_eq!(p.vault("ULBVault").unwrap().graph_groups.len(), 9);
        assert!(r.warnings.iter().any(|w| w.contains("ULBVault")), "ULBVault sans dossiers : avertissement");

        // Graphe global.
        assert_eq!(p.graph.extra_groups, vec![GraphGroup { query: "tag:#auto-capture".into(), color: "#fde047".into() }]);
        assert_eq!(p.graph.palette.len(), 8);
        assert_eq!(p.graph.palette[0], "#22d3ee");

        // Types de notes.
        for (ty, t) in kb["note_types"].as_object().unwrap().iter().filter(|(k, _)| !k.starts_with('_')) {
            let want: Vec<&str> = t["required"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()).collect();
            assert_eq!(p.required_fields(ty), want, "note_types.{ty}");
        }

        // Règles : route/skip importées (insensibles à la casse), import-chatgpt = info.
        assert_eq!(p.routing.rules.len(), 3);
        for rule in kb["routing"]["rules"].as_array().unwrap() {
            let pat = rule["pattern"].as_str().unwrap();
            match rule["action"].as_str().unwrap() {
                "import-chatgpt" => assert!(r.notes.iter().any(|n| n.contains(pat) && n.contains("import-chatgpt"))),
                act => {
                    let got = p.routing.rules.iter().find(|x| x.pattern == format!("(?i){pat}")).unwrap_or_else(|| panic!("règle {pat}"));
                    assert_eq!(got.action, act);
                    assert_eq!(got.vault.as_deref(), rule["vault"].as_str());
                    assert_eq!(got.folder.as_deref(), rule["folder"].as_str());
                }
            }
        }
        assert_eq!(p.watchers[0].path, "~/Inbox-Obsidian");
        assert_eq!(p.watchers[0].vault, "PersonalVault");
        assert_eq!(p.default_vault.as_deref(), Some("PersonalVault"));
        assert!(p.watchers[0].exclude.iter().any(|g| g == "_traite/**"));
        assert!(p.watchers[0].exclude.iter().any(|g| g == "_ignore/**"));

        // Ollama.
        assert_eq!(p.provider("ollama").unwrap().model_fast.as_deref(), Some("qwen2.5:7b"));
        assert_eq!(p.llm.policy, LlmPolicy::LocalOnly);

        // Regex de secrets : chacune est soit importée, soit citée dans l'avertissement.
        for s in kb["secrets_regex"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()) {
            let present = p.redact.extra_patterns.iter().any(|x| x == s);
            let warned = r.warnings.iter().any(|w| w.contains("secrets_regex") && w.contains(s));
            assert!(present ^ warned, "motif {s} : présent={present} avertissement={warned}");
        }
        // Et le moteur Rust accepte tous les motifs du dépôt (sinon : à réécrire).
        assert_eq!(p.redact.extra_patterns.len(), 9, "{:?}", r.warnings);
        // Le profil produit est valide et survit à un aller-retour TOML.
        assert!(p.validate().is_empty());
        assert_eq!(&Profile::parse(&p.to_toml().unwrap()).unwrap(), p);
    }
}
