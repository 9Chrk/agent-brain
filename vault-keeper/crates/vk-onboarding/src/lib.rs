//! Onboarding par QCM. Le questionnaire est **une donnée**
//! (`presets/questionnaire.yaml`) : ajouter une question ne demande aucun code.
//!
//! Effets d'une réponse :
//! * `{ preset: "profiles/dev.toml" }` : fusion profonde d'un fragment de profil ;
//! * `{ set: { "llm.policy": "local_only" } }` : affectation par chemin pointé.
//!   Dans un tableau de tables (`vaults`, `providers`…), un segment désigne
//!   l'élément par son `id` (`vaults.main.folders.X.sensitivity`), créé si absent.
//!   `{{value}}` est remplacé par la réponse libre.
//!
//! Sortie : un `Profile` validé + éventuellement `CUSTOM_NEEDS.md`.

#![allow(clippy::disallowed_methods)] // écrit CUSTOM_NEEDS.md (hors coffre)

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use vk_config::Profile;
use vk_types::{VkError, VkResult};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Single,
    Multi,
    Text,
    Path,
    Number,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Effect {
    Preset { preset: String },
    Set { set: BTreeMap<String, serde_yaml::Value> },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Opt {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub effects: Vec<Effect>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Question {
    pub id: String,
    pub question: String,
    pub kind: Kind,
    #[serde(default)]
    pub help: Option<String>,
    #[serde(default)]
    pub options: Vec<Opt>,
    /// Effets d'une réponse libre (text/path/number), `{{value}}` substitué.
    #[serde(default)]
    pub effects: Vec<Effect>,
    /// Branchements : id d'option → id de question suivante.
    #[serde(default)]
    pub next: BTreeMap<String, String>,
    #[serde(default)]
    pub default: Option<String>,
    /// Question sautée sauf si une option donnée a été choisie (`"llm_mode=api"`).
    #[serde(default)]
    pub only_if: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Questionnaire {
    pub questions: Vec<Question>,
}

/// Réponse : ids d'options (single/multi) ou texte libre.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Answer {
    Choices(Vec<String>),
    Free(String),
}

pub type Answers = BTreeMap<String, Answer>;

/// Id réservé à la question finale « un besoin non couvert ? ».
pub const CUSTOM_NEEDS_ID: &str = "custom_needs";

impl Questionnaire {
    pub fn parse(yaml: &str) -> VkResult<Self> {
        let questions: Vec<Question> = serde_yaml::from_str(yaml).map_err(|e| VkError::Config(format!("questionnaire : {e}")))?;
        let q = Self { questions };
        let errs = q.validate(None);
        if !errs.is_empty() {
            return Err(VkError::Config(errs.join(" ; ")));
        }
        Ok(q)
    }

    pub fn get(&self, id: &str) -> Option<&Question> {
        self.questions.iter().find(|q| q.id == id)
    }

    /// Vérifie ids uniques, cibles de `next`, options présentes, presets existants.
    pub fn validate(&self, presets_dir: Option<&Path>) -> Vec<String> {
        let mut e = vec![];
        let mut seen = std::collections::BTreeSet::new();
        for q in &self.questions {
            if !seen.insert(q.id.clone()) {
                e.push(format!("question en double : {}", q.id));
            }
            if matches!(q.kind, Kind::Single | Kind::Multi) && q.options.is_empty() {
                e.push(format!("{} : aucune option", q.id));
            }
            for (opt, target) in &q.next {
                if !q.options.iter().any(|o| &o.id == opt) {
                    e.push(format!("{} : next sur option inconnue {opt}", q.id));
                }
                if !self.questions.iter().any(|x| &x.id == target) {
                    e.push(format!("{} : next vers question inconnue {target}", q.id));
                }
            }
            if let Some(dir) = presets_dir {
                for eff in q.options.iter().flat_map(|o| &o.effects).chain(&q.effects) {
                    if let Effect::Preset { preset } = eff {
                        if !vk_types::distill::is_safe_relative(preset) || !dir.join(preset).is_file() {
                            e.push(format!("{} : preset introuvable ou chemin invalide {preset}", q.id));
                        }
                    }
                }
            }
        }
        e
    }

    /// Question suivante après `current` (branchement, puis ordre du fichier, en sautant les `only_if` non satisfaits).
    pub fn next_after(&self, current: Option<&str>, answers: &Answers) -> Option<&Question> {
        let start = match current {
            None => 0,
            Some(id) => {
                let q = self.get(id)?;
                if let Some(Answer::Choices(c)) = answers.get(id) {
                    if let Some(t) = c.iter().find_map(|o| q.next.get(o)) {
                        return self.get(t);
                    }
                }
                self.questions.iter().position(|x| x.id == id)? + 1
            }
        };
        self.questions[start..].iter().find(|q| self.applies(q, answers))
    }

    fn applies(&self, q: &Question, answers: &Answers) -> bool {
        let Some(cond) = &q.only_if else { return true };
        let Some((qid, opt)) = cond.split_once('=') else { return true };
        matches!(answers.get(qid.trim()), Some(Answer::Choices(c)) if c.iter().any(|x| x == opt.trim()))
    }

    /// Suite ordonnée des questions effectivement atteignables pour `answers`
    /// (en suivant [`Self::next_after`] depuis le début, avec garde-fou anti-cycle).
    pub fn active_questions(&self, answers: &Answers) -> Vec<&Question> {
        let mut out = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        let mut cur: Option<&str> = None;
        while let Some(q) = self.next_after(cur, answers) {
            if !seen.insert(q.id.as_str()) {
                break;
            }
            out.push(q);
            cur = Some(q.id.as_str());
        }
        out
    }

    /// Construit le profil à partir des réponses (en préservant les coffres/règles de `base` s'il est fourni).
    pub fn build_profile(&self, answers: &Answers, presets_dir: &Path, base: Option<&Profile>) -> VkResult<Profile> {
        let remap_main: Option<String> = base.and_then(|b| {
            if b.vault("main").is_some() {
                return None;
            }
            if let Some(Answer::Free(raw)) = answers.get("vault_path") {
                if !raw.trim().is_empty() {
                    let want = vk_config::normalize_root(&vk_config::expand_home(raw.trim()));
                    return b
                        .vaults
                        .iter()
                        .find(|v| !v.path.trim().is_empty() && vk_config::normalize_root(&v.root()) == want)
                        .map(|v| v.id.clone());
                }
            }
            b.default_vault_id().map(String::from)
        });
        let mut v = toml::Value::try_from(base.cloned().unwrap_or_default()).map_err(|e| VkError::Config(e.to_string()))?;
        for q in self.active_questions(answers) {
            let Some(a) = answers.get(&q.id) else { continue };
            let effects: Vec<(&Effect, Option<String>)> = match a {
                Answer::Choices(ids) => {
                    for id in ids {
                        if !q.options.iter().any(|o| &o.id == id) {
                            return Err(VkError::Config(format!("{} : option inconnue {id}", q.id)));
                        }
                    }
                    q.options.iter().filter(|o| ids.contains(&o.id)).flat_map(|o| o.effects.iter().map(|e| (e, None))).collect()
                }
                Answer::Free(s) => q.effects.iter().map(|e| (e, Some(s.clone()))).collect(),
            };
            let mut multi_arrays: BTreeMap<String, Vec<toml::Value>> = BTreeMap::new();
            for (eff, value) in effects {
                match eff {
                    Effect::Preset { preset } => {
                        if !vk_types::distill::is_safe_relative(preset) {
                            return Err(VkError::Config(format!("preset invalide {preset}")));
                        }
                        let text =
                            std::fs::read_to_string(presets_dir.join(preset)).map_err(|e| VkError::Config(format!("{preset} : {e}")))?;
                        let mut frag: toml::Value = toml::from_str(&text).map_err(|e| VkError::Config(format!("{preset} : {e}")))?;
                        // La table `[preset]` (nom, résumé) décrit le preset pour l'UI : pas du profil.
                        if let Some(t) = frag.as_table_mut() {
                            t.remove("preset");
                        }
                        if let Some(tid) = remap_main.as_deref() {
                            remap_frag_vault(&mut frag, tid);
                        }
                        merge(&mut v, frag);
                    }
                    Effect::Set { set } => {
                        for (path, val) in set {
                            let mut tv = yaml_to_toml(val, value.as_deref())?;
                            let mapped_path = match remap_main.as_deref() {
                                Some(tid) if path.starts_with("vaults.main.") => {
                                    format!("vaults.{tid}.{}", &path["vaults.main.".len()..])
                                }
                                Some(tid) if path.ends_with(".vault") && tv.as_str() == Some("main") => {
                                    tv = toml::Value::String(tid.to_string());
                                    path.clone()
                                }
                                _ => path.clone(),
                            };
                            if matches!(q.kind, Kind::Multi) {
                                if let toml::Value::Array(items) = tv {
                                    let acc = multi_arrays.entry(mapped_path.clone()).or_default();
                                    merge_multi_array(acc, items);
                                    set_path(&mut v, &mapped_path, toml::Value::Array(acc.clone()))?;
                                    continue;
                                }
                            }
                            set_path(&mut v, &mapped_path, tv)?;
                        }
                    }
                }
            }
        }
        // Un watcher sans dossier (question laissée vide) n'existe pas.
        if let Some(ws) = v.get_mut("watchers").and_then(|w| w.as_array_mut()) {
            ws.retain(|w| w.get("path").and_then(|p| p.as_str()).map(|p| !p.trim().is_empty()).unwrap_or(false));
        }
        let text = toml::to_string(&v).map_err(|e| VkError::Config(e.to_string()))?;
        Profile::parse(&text)
    }
}

fn merge_multi_array(acc: &mut Vec<toml::Value>, items: Vec<toml::Value>) {
    let has_wildcard = acc.iter().any(|x| x.as_str() == Some("*")) || items.iter().any(|x| x.as_str() == Some("*"));
    if has_wildcard {
        acc.clear();
        acc.push(toml::Value::String("*".into()));
        return;
    }
    for item in items {
        if !acc.contains(&item) {
            acc.push(item);
        }
    }
}

fn remap_frag_vault(frag: &mut toml::Value, tid: &str) {
    if let Some(vs) = frag.get_mut("vaults").and_then(|x| x.as_array_mut()) {
        for item in vs {
            if item.get("id").and_then(|i| i.as_str()) == Some("main") {
                if let Some(t) = item.as_table_mut() {
                    t.insert("id".into(), toml::Value::String(tid.to_string()));
                }
            }
        }
    }
    if let Some(rs) = frag.get_mut("routing").and_then(|r| r.get_mut("rules")).and_then(|x| x.as_array_mut()) {
        for r in rs {
            if r.get("vault").and_then(|v| v.as_str()) == Some("main") {
                if let Some(t) = r.as_table_mut() {
                    t.insert("vault".into(), toml::Value::String(tid.to_string()));
                }
            }
        }
    }
}

fn yaml_to_toml(v: &serde_yaml::Value, free: Option<&str>) -> VkResult<toml::Value> {
    use serde_yaml::Value as Y;
    Ok(match v {
        Y::Bool(b) => toml::Value::Boolean(*b),
        Y::Number(n) => {
            n.as_i64().map(toml::Value::Integer).or_else(|| n.as_f64().map(toml::Value::Float)).unwrap_or(toml::Value::Integer(0))
        }
        Y::String(s) if s == "{{number}}" => {
            let n = free
                .and_then(|f| f.trim().replace(',', ".").parse::<f64>().ok())
                .ok_or_else(|| VkError::Config("nombre attendu".into()))?;
            toml::Value::Float(n)
        }
        Y::String(s) => toml::Value::String(match free {
            Some(f) => s.replace("{{value}}", f.trim()),
            None => s.clone(),
        }),
        Y::Sequence(seq) => toml::Value::Array(seq.iter().map(|x| yaml_to_toml(x, free)).collect::<VkResult<_>>()?),
        Y::Mapping(m) => {
            let mut t = toml::map::Map::new();
            for (k, x) in m {
                t.insert(k.as_str().unwrap_or_default().to_string(), yaml_to_toml(x, free)?);
            }
            toml::Value::Table(t)
        }
        _ => return Err(VkError::Config("valeur YAML non supportée".into())),
    })
}

/// Fusion profonde : tables fusionnées, tableaux de tables fusionnés par `id`
/// (ou concaténés sans `id`), scalaires et listes simples remplacés.
pub fn merge(dst: &mut toml::Value, src: toml::Value) {
    match (dst, src) {
        (toml::Value::Table(d), toml::Value::Table(s)) => {
            for (k, v) in s {
                match d.get_mut(&k) {
                    Some(existing) => merge(existing, v),
                    None => {
                        d.insert(k, v);
                    }
                }
            }
        }
        (toml::Value::Array(d), toml::Value::Array(s)) if s.iter().all(|x| x.get("id").is_some()) => {
            for item in s {
                let id = item.get("id").cloned();
                match d.iter_mut().find(|x| x.get("id") == id.as_ref()) {
                    Some(existing) => merge(existing, item),
                    None => d.push(item),
                }
            }
        }
        // Tableaux de tables sans id (ex. `routing.rules`) : concaténation sans doublon.
        (toml::Value::Array(d), toml::Value::Array(s)) if !s.is_empty() && s.iter().all(|x| x.is_table()) => {
            for item in s {
                if !d.contains(&item) {
                    d.push(item);
                }
            }
        }
        (d, s) => *d = s,
    }
}

/// Affectation par chemin pointé (clés entre guillemets non supportées : les noms
/// de dossiers avec un point sont rares ; utiliser un preset dans ce cas).
pub fn set_path(root: &mut toml::Value, path: &str, val: toml::Value) -> VkResult<()> {
    let segs: Vec<&str> = path.split('.').collect();
    let mut cur = root;
    for (i, seg) in segs.iter().enumerate() {
        let last = i == segs.len() - 1;
        cur = match cur {
            toml::Value::Table(t) => {
                if last {
                    t.insert(seg.to_string(), val);
                    return Ok(());
                }
                if !t.contains_key(*seg) {
                    // `vaults`, `providers`, `watchers` sont des tableaux de tables.
                    let arr = matches!(*seg, "vaults" | "providers" | "watchers");
                    t.insert(seg.to_string(), if arr { toml::Value::Array(vec![]) } else { toml::Value::Table(Default::default()) });
                }
                t.get_mut(*seg).ok_or_else(|| VkError::Config(path.into()))?
            }
            toml::Value::Array(a) => {
                let pos = match a.iter().position(|x| x.get("id").and_then(|i| i.as_str()) == Some(seg)) {
                    Some(p) => p,
                    None => {
                        let mut t = toml::map::Map::new();
                        t.insert("id".into(), toml::Value::String(seg.to_string()));
                        a.push(toml::Value::Table(t));
                        a.len() - 1
                    }
                };
                if last {
                    return Err(VkError::Config(format!("{path} : affectation d'un élément entier interdite")));
                }
                &mut a[pos]
            }
            _ => return Err(VkError::Config(format!("{path} : « {seg} » n'est pas une table"))),
        };
    }
    Ok(())
}

fn is_builtin_pipeline(name: &str) -> bool {
    matches!(name, "ingest-default" | "archive-only" | "capture" | "cours-pdf" | "cours-sync" | "transcript")
}

/// Produit une copie entièrement anonymisée d'un [`Profile`] pour export ou partage
/// (ex. `CUSTOM_NEEDS.md`) : pseudonymise de manière cohérente les identifiants de coffres,
/// watchers et fournisseurs, masque tous les chemins, noms de dossiers, descriptions, motifs,
/// URLs et commandes, tout en conservant les métadonnées diagnostiques (politiques, modèles,
/// priorités, budgets).
pub fn anonymize_profile_for_export(profile: &Profile) -> Profile {
    let mut anon = profile.clone();

    let vault_map: BTreeMap<String, String> =
        anon.vaults.iter().enumerate().map(|(i, v)| (v.id.clone(), format!("vault-{}", i + 1))).collect();
    let provider_map: BTreeMap<String, String> =
        anon.providers.iter().enumerate().map(|(i, p)| (p.id.clone(), format!("provider-{}", i + 1))).collect();

    let map_vault = |id: &str| vault_map.get(id).cloned().unwrap_or_else(|| "vault-unknown".into());
    let map_provider = |id: &str| provider_map.get(id).cloned().unwrap_or_else(|| "provider-unknown".into());

    anon.default_vault = anon.default_vault.as_deref().map(&map_vault);

    for v in &mut anon.vaults {
        let new_id = map_vault(&v.id);
        v.id = new_id.clone();
        v.path = format!("<chemin du coffre {new_id}>");
        if v.archive_dir != "99-Archives" {
            v.archive_dir = "<masqué>".into();
        }
        if v.inbox_dir != "00-Inbox" {
            v.inbox_dir = "<masqué>".into();
        }
        if v.desc.is_some() {
            v.desc = Some("<masqué>".into());
        }
        let redacted_folders = v
            .folders
            .values()
            .enumerate()
            .map(|(i, f)| {
                (
                    format!("folder-{}", i + 1),
                    vk_config::FolderCfg { color: f.color.clone(), default_type: None, sensitivity: f.sensitivity, desc: None },
                )
            })
            .collect();
        v.folders = redacted_folders;
        v.graph_groups.clear();
        for pid in v.llm_routing.values_mut() {
            *pid = map_provider(pid);
        }
        v.note_types.clear();
    }

    for (i, w) in anon.watchers.iter_mut().enumerate() {
        let new_id = format!("watcher-{}", i + 1);
        w.id = new_id.clone();
        w.path = format!("<dossier surveillé {new_id}>");
        w.vault = map_vault(&w.vault);
        if !is_builtin_pipeline(&w.pipeline) {
            w.pipeline = "<masqué>".into();
        }
        if w.folder.is_some() {
            w.folder = Some("<masqué>".into());
        }
        if !w.include.is_empty() {
            w.include = vec!["<masqué>".into()];
        }
        if !w.exclude.is_empty() {
            w.exclude = vec!["<masqué>".into()];
        }
    }

    for p in &mut anon.providers {
        p.id = map_provider(&p.id);
        if p.base_url.is_some() {
            p.base_url = Some("<masqué>".into());
        }
        if p.command.is_some() {
            p.command = Some("<masqué>".into());
        }
    }

    for pid in anon.llm.routing.values_mut() {
        *pid = map_provider(pid);
    }
    anon.llm.classifier.provider = anon.llm.classifier.provider.as_deref().map(&map_provider);
    for (i, r) in anon.llm.routes.iter_mut().enumerate() {
        r.name = format!("route-{}", i + 1);
        r.provider = map_provider(&r.provider);
        if let Some(rv) = &mut r.review {
            rv.provider = map_provider(&rv.provider);
        }
    }

    for r in &mut anon.routing.rules {
        r.pattern = "<masqué>".into();
        r.vault = r.vault.as_deref().map(&map_vault);
        if r.folder.is_some() {
            r.folder = Some("<masqué>".into());
        }
        if r.note_type.is_some() {
            r.note_type = Some("<masqué>".into());
        }
    }

    if !anon.redact.extra_patterns.is_empty() {
        anon.redact.extra_patterns = vec!["<masqué>".into()];
    }

    if !is_builtin_pipeline(&anon.app.default_pipeline) {
        anon.app.default_pipeline = "<masqué>".into();
    }
    if anon.app.whisper_model.is_some() {
        anon.app.whisper_model = Some("<configuré>".into());
    }

    let default_capture = vk_config::CaptureCfg::default();
    anon.capture.vault = anon.capture.vault.as_deref().map(&map_vault);
    anon.capture.prefs_vault = anon.capture.prefs_vault.as_deref().map(&map_vault);
    anon.capture.prefs_note = "<masqué>".into();
    anon.capture.projects_dir = "<masqué>".into();
    anon.capture.sessions_dir = "<masqué>".into();
    anon.capture.runbooks_dir = "<masqué>".into();
    anon.capture.architecture_dir = "<masqué>".into();
    anon.capture.index_note = "<masqué>".into();
    if anon.capture.milestone_patterns != default_capture.milestone_patterns && !anon.capture.milestone_patterns.is_empty() {
        anon.capture.milestone_patterns = vec!["<masqué>".into()];
    }

    anon.graph.extra_groups.clear();
    anon.note_types.clear();

    anon
}

/// Contenu de `CUSTOM_NEEDS.md` : besoin, profil anonymisé, points d'extension
/// pertinents (tirés de `docs/extending/`) et prompt prêt à coller dans un agent.
pub fn custom_needs_md(need: &str, profile: &Profile, extending_docs: &[(String, String)]) -> String {
    let anon = anonymize_profile_for_export(profile);
    let profile_toml = anon.to_toml().unwrap_or_default();
    let need_l = need.to_lowercase();
    let keywords: &[(&str, &[&str])] = &[
        ("add-converter.md", &["format", "fichier", "epub", "pptx", "convert", "import"]),
        ("add-provider.md", &["api", "fournisseur", "modèle", "model", "llm"]),
        ("add-agent-adapter.md", &["agent", "cli", "codex", "gemini", "claude"]),
        ("add-stage.md", &["étape", "pipeline", "traduire", "résumer", "transform"]),
        ("add-question.md", &["question", "qcm", "onboarding"]),
        ("add-screen.md", &["écran", "interface", "ui", "bouton", "vue"]),
        ("ascii.md", &["animation", "ascii", "fond"]),
        ("add-plugin.md", &["plugin", "wasm", "extension"]),
    ];
    let mut relevant: Vec<&(String, String)> = extending_docs
        .iter()
        .filter(|(file, _)| keywords.iter().any(|(f, ks)| f == file && ks.iter().any(|k| need_l.contains(k))))
        .collect();
    if relevant.is_empty() {
        relevant = extending_docs.iter().collect();
    }
    let points = relevant.iter().map(|(f, t)| format!("- `docs/extending/{f}` — {t}")).collect::<Vec<_>>().join("\n");
    format!(
        "# Besoin non couvert — Vault Keeper\n\n\
         > **Confidentialité de cet export** : ce fichier inclut le texte de besoin que vous avez saisi \
         ci-dessous ainsi qu'une version anonymisée de votre profil (identifiants pseudonymisés `vault-1`, \
         `watcher-1`, `provider-1`, chemins locaux, noms de dossiers, descriptions, motifs de routage, \
         URLs et commandes masqués). **Aucun secret** (clé API, jeton, trousseau OS) n'y est inclus.\n\n\
         ## Besoin exprimé\n\n{need}\n\n\
         ## Points d'extension pertinents\n\n{points}\n\n\
         Règle d'or : commencer par la configuration (`profile.toml`), puis une recette (`presets/`), \
         et seulement ensuite du code (voir la table « je veux X → je modifie Y » dans `AGENTS.md`).\n\n\
         ## Profil actuel (anonymisé, sans secret)\n\n```toml\n{profile_toml}```\n\n\
         ## Prompt à coller dans ton agent\n\n```text\n\
         Je travaille sur le dépôt Vault Keeper. Lis d'abord AGENTS.md à la racine puis le AGENTS.md du crate concerné.\n\
         Mon besoin : {need}\n\
         Contraintes : aucun réseau hors vk-llm, aucune écriture de coffre hors vk-vault (via un WritePlan), \
         tests + `just test` verts, checklist sécurité de la recette respectée.\n\
         Commence par me proposer le niveau d'extension le plus simple (config > recette > code).\n```\n"
    )
}

/// Option « garde la mienne » : un coffre sans dossier déclaré reçoit ses
/// dossiers de premier niveau existants (hors cachés et archives).
pub fn detect_folders(p: &mut Profile) {
    for v in p.vaults.iter_mut() {
        if !v.folders.is_empty() {
            continue;
        }
        if let Ok(rd) = std::fs::read_dir(v.root()) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().into_owned();
                if e.path().is_dir() && !n.starts_with('.') && n != v.archive_dir && vk_types::distill::is_safe_relative(&n) {
                    v.folders.insert(n, Default::default());
                }
            }
        }
    }
}

/// Titres des recettes de `docs/extending/` : (fichier, première ligne `# …`).
pub fn extending_index(dir: &Path) -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let name = e.file_name().to_string_lossy().into_owned();
                    if !name.ends_with(".md") {
                        return None;
                    }
                    let t = std::fs::read_to_string(e.path()).ok()?;
                    let title = t.lines().find_map(|l| l.strip_prefix("# ")).unwrap_or(&name).to_string();
                    Some((name, title))
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

pub fn write_custom_needs(path: &Path, content: &str) -> VkResult<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| VkError::Other(e.to_string()))?;
    }
    std::fs::write(path, content).map_err(|e| VkError::Other(e.to_string()))
}

pub mod presets;
pub mod scan;
pub use presets::{apply_usage_preset, list_usage_presets, preview_usage_preset};
pub use scan::scan_vault_path;

#[cfg(test)]
mod tests;
