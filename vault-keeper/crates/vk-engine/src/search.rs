//! Recherche plein texte : réindexation des coffres et requêtes.
//!
//! Lecture seule côté coffre (`Vault::iter_notes` + `Vault::read`) ; l'index vit
//! dans la base interne (`vk-queue`). Port de `rebuild_index` / `index_single_note`
//! de `kb/search.py`, mais incrémental (empreinte sha256 par note).

use crate::Engine;
use regex::Regex;
use std::sync::OnceLock;
use vk_queue::{NoteDoc, SearchHit};
use vk_types::{PauseScope, VkResult};
use vk_vault::render::extract_meta;
use vk_vault::sha256_hex;

/// Notes générées, jamais indexées (comme `00-Index/QUALITE` en Python).
const SKIP_PREFIXES: &[&str] = &["00-Index/QUALITE", "00-Index/AUTO-INDEX"];

trait EmbedBackend {
    fn embed(&self, provider: &str, base_url: &str, model: &str, text: &str) -> VkResult<Vec<f32>>;
    fn model_digest(&self, base_url: &str, model: &str) -> Option<String>;
}

struct GuardedEmbedBackend {
    http: vk_llm::GuardedHttp,
}

impl EmbedBackend for GuardedEmbedBackend {
    fn embed(&self, provider: &str, base_url: &str, model: &str, text: &str) -> VkResult<Vec<f32>> {
        self.http.embed_local_ollama(provider, base_url, model, text)
    }

    fn model_digest(&self, base_url: &str, model: &str) -> Option<String> {
        self.http.ollama_model_digest(base_url, model)
    }
}

fn clean_body(body: &str) -> String {
    static LINK: OnceLock<Regex> = OnceLock::new();
    let link = LINK.get_or_init(|| Regex::new(r"\[\[([^\]|]+)(?:\|[^\]]+)?\]\]").expect("regex"));
    link.replace_all(body, "$1").chars().filter(|c| !"*_#>`".contains(*c)).collect()
}

/// (titre, tags + alias, corps nettoyé) d'une note Markdown brute.
fn extract(rel: &str, text: &str) -> (String, Vec<String>, String) {
    let meta = extract_meta(rel, text);
    let (_, _, body) = vk_vault::render::split_frontmatter(text);
    let mut tags = meta.tags;
    if let Some(nt) = meta.note_type {
        if !tags.iter().any(|t| t.eq_ignore_ascii_case(&nt)) {
            tags.push(nt);
        }
    }
    let mut title = meta.title;
    if !meta.aliases.is_empty() {
        // Ajoute les alias au corps indexé sans polluer l'affichage du titre.
        let mut full_body = clean_body(body);
        full_body.push('\n');
        full_body.push_str(&meta.aliases.join(" "));
        return (title, tags, full_body);
    }
    if title.is_empty() {
        title = rel.rsplit('/').next().unwrap_or(rel).to_string();
    }
    (title, tags, clean_body(body))
}

impl Engine {
    /// Retourne `(provider_id, base_url, model)` si des embeddings locaux Ollama sont activés (opt-in).
    fn local_embed_cfg(&self) -> Option<(String, String, String)> {
        let p = self.profile();
        let model = p.app.embed_model.as_deref()?.trim();
        if model.is_empty() {
            return None;
        }
        let prov = p
            .providers
            .iter()
            .find(|pc| pc.enabled && pc.kind == vk_types::ProviderKind::Local && pc.flavor.as_deref().unwrap_or("ollama") == "ollama")?;
        let base = vk_llm::egress::base_url_of(prov).ok()?;
        Some((prov.id.clone(), base, model.to_string()))
    }

    fn embed_backend(&self) -> GuardedEmbedBackend {
        let http = self.http.read().unwrap_or_else(|x| x.into_inner()).clone();
        GuardedEmbedBackend { http }
    }

    /// Vérifie si les appels d'embeddings locaux sont autorisés (`VK-24`) :
    /// respecte la pause fournisseur, la pause globale et la pause thermique locale.
    fn embed_allowed(&self, prov_id: &str, _interactive: bool) -> bool {
        if self.queue.is_paused(&PauseScope::Provider(prov_id.into())).unwrap_or(false) {
            return false;
        }
        if self.queue.is_paused(&PauseScope::Global).unwrap_or(false) {
            return false;
        }
        if self.thermal_status().throttle.local_llm_paused {
            return false;
        }
        true
    }

    /// Origine canonique d'un espace vectoriel Ollama (`base` normalisée + digest optionnel, `VK-77`).
    #[allow(dead_code)]
    fn embed_origin(&self, base: &str, model: &str) -> String {
        Self::embed_origin_with(base, model, &self.embed_backend())
    }

    fn embed_origin_with(base: &str, model: &str, backend: &dyn EmbedBackend) -> String {
        let normalized = base.trim().trim_end_matches('/');
        match backend.model_digest(normalized, model).as_deref().map(str::trim).filter(|d| !d.is_empty()) {
            Some(digest) => format!("{normalized}@{digest}"),
            None => normalized.to_string(),
        }
    }

    /// Réindexe un coffre (ou tous si `None`) : ajoute/met à jour les notes
    /// modifiées, retire les notes supprimées. Renvoie le nombre de notes
    /// (ré)indexées. N'écrit jamais dans un coffre.
    pub fn reindex(&self, vault: Option<&str>) -> VkResult<usize> {
        let backend = self.embed_backend();
        self.reindex_with(vault, &backend)
    }

    fn reindex_with(&self, vault: Option<&str>, backend: &dyn EmbedBackend) -> VkResult<usize> {
        let ids: Vec<String> = match vault {
            Some(v) => vec![v.to_string()],
            None => self.profile().vaults.iter().map(|v| v.id.clone()).collect(),
        };
        let embed_cfg = self.local_embed_cfg();
        let embed_ctx: Option<(String, String, String, String)> = match embed_cfg {
            Some((prov_id, base, model)) => {
                if self.embed_allowed(&prov_id, false) {
                    let origin = Self::embed_origin_with(&base, &model, backend);
                    Some((prov_id, base, model, origin))
                } else {
                    self.hub.log(
                        "info",
                        format!("embeddings locaux suspendus pour {prov_id} (pause ou régulation thermique) — mode plein texte uniquement"),
                    );
                    None
                }
            }
            None => None,
        };
        let mut embed_ok = embed_ctx.is_some();
        let mut changed = 0;
        for id in ids {
            // Coffre introuvable sur disque : on ne le crée pas, on ignore (index conservé).
            let known = self.profile().vault(&id).map(|v| v.root().is_dir());
            match known {
                None => return Err(vk_types::VkError::Config(format!("coffre inconnu : {id}"))),
                Some(false) => continue,
                Some(true) => {}
            }
            let v = self.open_vault(&id)?;
            let scan = v.scan_notes();
            let mut keep = vec![];
            let mut read_errors: Vec<String> = vec![];
            for rel in scan.notes {
                if SKIP_PREFIXES.iter().any(|p| rel.starts_with(p)) {
                    continue;
                }
                let text = match v.read(&format!("{rel}.md")) {
                    Ok(Some(t)) => t,
                    Ok(None) => continue,
                    Err(err) => {
                        read_errors.push(format!("{rel}: {err}"));
                        continue;
                    }
                };
                let (title, tags, body) = extract(&rel, &text);
                let fp = sha256_hex(text.as_bytes());
                if self.queue.index_note(&NoteDoc { vault: &id, path: &rel, title: &title, tags: &tags, body: &body, fingerprint: &fp })? {
                    changed += 1;
                }
                // Embeddings locaux opt-in (best-effort : si Ollama est éteint, on bascule sur FTS5 seul).
                if embed_ok {
                    if let Some((prov_id, base, model, origin)) = &embed_ctx {
                        if !self.embed_allowed(prov_id, false) {
                            embed_ok = false;
                        } else if !self.queue.has_embedding_with_origin(&id, &rel, model, origin, &fp).unwrap_or(false) {
                            let sample = format!("{title}\n{}\n{body}", tags.join(" "));
                            match backend.embed(prov_id, base, model, &sample) {
                                Ok(vec) => {
                                    let _ = self.queue.upsert_embedding_with_origin(&id, &rel, model, origin, &vec, &fp);
                                }
                                Err(_) => embed_ok = false,
                            }
                        }
                    }
                }
                keep.push(rel);
            }
            let root_changed = self.profile().vault(&id).is_none_or(|cfg| cfg.root() != v.root());
            if root_changed {
                self.hub.log(
                    "warn",
                    format!("réindexation {id} : racine du coffre modifiée pendant le scan — fraîcheur dégradée, index purgé"),
                );
                self.queue.purge_search_vault(&id)?;
            } else if !scan.errors.is_empty() || !read_errors.is_empty() {
                let sample = scan.errors.first().or_else(|| read_errors.first()).map(String::as_str).unwrap_or("");
                self.hub.log(
                    "warn",
                    format!(
                        "réindexation {id} incomplète ({} erreur(s) de parcours, {} erreur(s) de lecture ; ex. {sample}) — suppression des absents ignorée (fraîcheur dégradée)",
                        scan.errors.len(),
                        read_errors.len()
                    ),
                );
            } else {
                changed += self.queue.remove_missing(&id, &keep)?;
                let root_str = v.root().to_string_lossy();
                self.queue.set_search_scan_complete(&id, Some(&root_str))?;
            }
        }
        Ok(changed)
    }

    /// Recherche plein texte (et hybride FTS5 + sémantique RRF si `app.embed_model` local est actif).
    /// Si l'index n'a pas encore achevé un scan complet pour la portée demandée, il est construit paresseusement avant la requête.
    pub fn search(&self, query: &str, vault: Option<&str>, limit: usize) -> VkResult<Vec<SearchHit>> {
        let backend = self.embed_backend();
        self.search_with(query, vault, limit, &backend)
    }

    fn search_with(&self, query: &str, vault: Option<&str>, limit: usize, backend: &dyn EmbedBackend) -> VkResult<Vec<SearchHit>> {
        let profile = self.profile();
        let active: Vec<String> = profile.vaults.iter().map(|cfg| cfg.id.clone()).collect();
        if let Some(id) = vault {
            let Some(vcfg) = profile.vault(id) else {
                return Err(vk_types::VkError::Config(format!("coffre inconnu : {id}")));
            };
            let root_str = vcfg.root().to_string_lossy().into_owned();
            if !self.queue.is_search_scan_complete(id, &root_str)? {
                self.reindex_with(Some(id), backend)?;
            }
        } else {
            for vcfg in &profile.vaults {
                let root_str = vcfg.root().to_string_lossy().into_owned();
                if !self.queue.is_search_scan_complete(&vcfg.id, &root_str)? {
                    self.reindex_with(Some(&vcfg.id), backend)?;
                }
            }
        }
        let fts_hits = self.queue.search_scoped(query, vault, Some(&active), limit)?;
        if !vk_queue::search::supports_semantic_search(query) {
            return Ok(fts_hits);
        }
        if let Some((prov_id, base, model)) = self.local_embed_cfg() {
            if self.embed_allowed(&prov_id, true) {
                let origin = Self::embed_origin_with(&base, &model, backend);
                if self.queue.embedding_count_with_origin(vault, &model, &origin).unwrap_or(0) > 0 {
                    if let Ok(qvec) = backend.embed(&prov_id, &base, &model, query) {
                        if let Ok(sem_hits) = self.queue.semantic_search_with_origin(&qvec, &model, &origin, vault, Some(&active), limit) {
                            if !sem_hits.is_empty() {
                                return Ok(vk_queue::search::hybrid_fuse_rrf(fts_hits, sem_hits, limit));
                            }
                        }
                    }
                }
            }
        }
        Ok(fts_hits)
    }

    /// Lit le contenu Markdown brut d'une note du coffre (lecture seule, bornée par la jail).
    pub fn read_note(&self, vault: &str, path: &str) -> VkResult<String> {
        let rel = path.trim().trim_end_matches(".md");
        if rel.is_empty() {
            return Err(vk_types::VkError::Config("chemin de note vide".into()));
        }
        let file = format!("{rel}.md");
        self.open_vault(vault)?.read(&file)?.ok_or_else(|| vk_types::VkError::Config(format!("note introuvable : {rel}")))
    }

    /// URL `obsidian://open?…` d'une note trouvée par la recherche. Le chemin
    /// passe par la jail du coffre et la note doit exister : impossible d'ouvrir
    /// autre chose qu'une note `.md` d'un coffre connu.
    pub fn obsidian_url_for_note(&self, vault: &str, path: &str) -> VkResult<String> {
        let rel = path.trim_end_matches(".md");
        if rel.is_empty() {
            return Err(vk_types::VkError::Config("chemin de note vide".into()));
        }
        let file = format!("{rel}.md");
        if !self.open_vault(vault)?.exists(&file) {
            return Err(vk_types::VkError::Config(format!("note introuvable : {rel}")));
        }
        let name = self.vault_folder_name(vault).ok_or_else(|| vk_types::VkError::Config(format!("coffre inconnu : {vault}")))?;
        Ok(crate::history::obsidian_url(&name, &file))
    }

    /// Met à jour l'index pour les chemins qui viennent d'être écrits
    /// (`written` : chemins relatifs, avec ou sans `.md`). Best effort.
    pub(crate) fn index_written(&self, vault: &str, written: &[String]) {
        let r: VkResult<()> = (|| {
            // Scan initial non terminé pour ce coffre : la construction paresseuse
            // de `search` s'en chargera (sinon un index partiel passerait pour complet).
            let profile = self.profile();
            let Some(vcfg) = profile.vault(vault) else {
                return Ok(());
            };
            let root_str = vcfg.root().to_string_lossy().into_owned();
            if !self.queue.is_search_scan_complete(vault, &root_str)? {
                return Ok(());
            }
            let v = self.open_vault(vault)?;
            for w in written.iter().filter(|w| w.ends_with(".md")) {
                let rel = w.trim_end_matches(".md");
                if SKIP_PREFIXES.iter().any(|p| rel.starts_with(p)) {
                    continue;
                }
                if let Some(text) = v.read(w)? {
                    let (title, tags, body) = extract(rel, &text);
                    let fp = sha256_hex(text.as_bytes());
                    self.queue.index_note(&NoteDoc { vault, path: rel, title: &title, tags: &tags, body: &body, fingerprint: &fp })?;
                } else {
                    self.queue.remove_note(vault, rel)?;
                }
            }
            Ok(())
        })();
        if let Err(er) = r {
            self.hub.log("warn", format!("indexation de recherche impossible : {er}"));
        }
    }

    /// Synchronise l'index FTS5 après annulation / purge d'une opération d'écriture.
    pub(crate) fn sync_reverted_note(&self, vault: &str, u: &vk_vault::UndoEntry) {
        let mut touched = vec![u.path.clone()];
        if let Some(src) = &u.moved_from {
            touched.push(src.clone());
        }
        // Si la note n'existe plus sur disque (création annulée / purgée), `index_written`
        // appelle désormais `remove_note` ; si elle a été restaurée, elle est réindexée.
        self.index_written(vault, &touched);
    }
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use vk_config::AppPaths;
    use vk_system::SimulatedProbe;
    use vk_types::system::{PowerSource, SystemSample, ThermalLevel};

    #[test]
    fn extraction_frontmatter() {
        let (t, tags, b) = extract("a/Note", "---\ntitle: \"Mon titre\"\ntags: [maths, #algèbre]\n---\nVoir [[Autre|alias]] et **gras**\n");
        assert_eq!(t, "Mon titre");
        assert_eq!(tags, vec!["maths", "algèbre"]);
        assert!(b.contains("Voir Autre et gras"), "{b}");
        let (t, tags, _) = extract("a/Sans-titre", "# juste du texte");
        assert_eq!(t, "Sans-titre");
        assert!(tags.is_empty());
    }

    fn engine(d: &std::path::Path) -> (Arc<Engine>, PathBuf) {
        let vault = d.join("Coffre");
        std::fs::create_dir_all(vault.join("01-Cours")).unwrap();
        let paths = AppPaths::under(&d.join("app"));
        paths.ensure().unwrap();
        std::fs::write(
            paths.profile(),
            format!("version = 1\n[[vaults]]\nid = \"main\"\npath = '{}'\npolicy = \"review\"\n", vault.display()),
        )
        .unwrap();
        let presets = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../presets");
        (Engine::open(paths, presets, Arc::new(vk_secrets::MemoryStore::default())).unwrap(), vault)
    }

    fn engine_with_embed(d: &std::path::Path, base_url: &str, model: &str) -> (Arc<Engine>, PathBuf) {
        let vault = d.join("Coffre");
        std::fs::create_dir_all(vault.join("01-Cours")).unwrap();
        let paths = AppPaths::under(&d.join("app"));
        paths.ensure().unwrap();
        std::fs::write(
            paths.profile(),
            format!(
                r#"
version = 1
[app]
embed_model = "{model}"
[[vaults]]
id = "main"
path = '{v}'
policy = "review"
[[providers]]
id = "local"
kind = "local"
flavor = "ollama"
base_url = "{base_url}"
model_fast = "m"
"#,
                v = vault.display(),
            ),
        )
        .unwrap();
        let presets = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../presets");
        (Engine::open(paths, presets, Arc::new(vk_secrets::MemoryStore::default())).unwrap(), vault)
    }

    type EmbedTextFn = Box<dyn Fn(&str) -> Vec<f32> + Send + Sync>;

    struct MockServerCfg {
        digest: Option<String>,
        vec_for_text: EmbedTextFn,
    }

    struct MockEmbedBackend {
        servers: Mutex<BTreeMap<String, MockServerCfg>>,
        embed_calls: AtomicUsize,
        digest_calls: AtomicUsize,
    }

    impl MockEmbedBackend {
        fn new() -> Self {
            Self { servers: Mutex::new(BTreeMap::new()), embed_calls: AtomicUsize::new(0), digest_calls: AtomicUsize::new(0) }
        }
        fn register(&self, base_url: &str, digest: Option<&str>, f: impl Fn(&str) -> Vec<f32> + Send + Sync + 'static) {
            let key = base_url.trim().trim_end_matches('/').to_string();
            self.servers.lock().unwrap().insert(key, MockServerCfg { digest: digest.map(String::from), vec_for_text: Box::new(f) });
        }
        fn calls(&self) -> usize {
            self.embed_calls.load(Ordering::SeqCst)
        }
        fn reset_calls(&self) {
            self.embed_calls.store(0, Ordering::SeqCst);
            self.digest_calls.store(0, Ordering::SeqCst);
        }
    }

    impl EmbedBackend for MockEmbedBackend {
        fn embed(&self, _provider: &str, base_url: &str, _model: &str, text: &str) -> VkResult<Vec<f32>> {
            self.embed_calls.fetch_add(1, Ordering::SeqCst);
            let key = base_url.trim().trim_end_matches('/');
            let map = self.servers.lock().unwrap();
            let srv = map.get(key).ok_or_else(|| vk_types::VkError::Other(format!("serveur inconnu : {key}")))?;
            Ok((srv.vec_for_text)(text))
        }

        fn model_digest(&self, base_url: &str, _model: &str) -> Option<String> {
            self.digest_calls.fetch_add(1, Ordering::SeqCst);
            let key = base_url.trim().trim_end_matches('/');
            self.servers.lock().unwrap().get(key).and_then(|s| s.digest.clone())
        }
    }

    #[test]
    fn recherche_corps_titre_tag_et_suppression() {
        let d = tempfile::tempdir().unwrap();
        let (e, vault) = engine(d.path());
        std::fs::write(
            vault.join("01-Cours/Groupes.md"),
            "---\ntitle: Théorie des groupes\ntags: [algebre]\n---\nUn sous-groupe distingué est normal.\n",
        )
        .unwrap();
        std::fs::write(vault.join("01-Cours/Anneaux.md"), "# Anneaux\nUn idéal bilatère.\n").unwrap();

        // Index vide : construit paresseusement.
        let by_body = e.search("distingue", None, 5).unwrap();
        assert_eq!(by_body.len(), 1);
        assert_eq!((by_body[0].vault.as_str(), by_body[0].path.as_str()), ("main", "01-Cours/Groupes"));
        assert_eq!(by_body[0].title, "Théorie des groupes");
        assert_eq!(e.search("theorie", Some("main"), 5).unwrap().len(), 1);
        assert_eq!(e.search("algebre", None, 5).unwrap().len(), 1);
        assert_eq!(e.search("anneaux", None, 5).unwrap()[0].title, "Anneaux"); // titre = nom du fichier
        assert!(e.search("zzzinconnu", None, 5).unwrap().is_empty());

        // Incrémental : rien ne change ; modification et suppression prises en compte.
        assert_eq!(e.reindex(None).unwrap(), 0);
        std::fs::write(vault.join("01-Cours/Anneaux.md"), "# Anneaux\nUn corps commutatif.\n").unwrap();
        std::fs::remove_file(vault.join("01-Cours/Groupes.md")).unwrap();
        assert_eq!(e.reindex(Some("main")).unwrap(), 2); // 1 mise à jour + 1 retrait
        assert!(e.search("distingue", None, 5).unwrap().is_empty());
        assert_eq!(e.search("commutatif", None, 5).unwrap().len(), 1);
        assert!(e.reindex(Some("inconnu")).is_err());
    }

    #[test]
    fn url_obsidian_d_une_note_trouvee() {
        let d = tempfile::tempdir().unwrap();
        let (e, vault) = engine(d.path());
        std::fs::write(vault.join("01-Cours/Groupes.md"), "# Groupes\n").unwrap();
        let url = e.obsidian_url_for_note("main", "01-Cours/Groupes").unwrap();
        assert_eq!(url, "obsidian://open?vault=Coffre&file=01-Cours%2FGroupes");
        assert_eq!(e.obsidian_url_for_note("main", "01-Cours/Groupes.md").unwrap(), url);
        assert!(e.obsidian_url_for_note("main", "01-Cours/Absente").is_err());
        assert!(e.obsidian_url_for_note("main", "../../etc/passwd").is_err());
        assert!(e.obsidian_url_for_note("main", "").is_err());
        assert!(e.obsidian_url_for_note("inconnu", "01-Cours/Groupes").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn vk12_unreadable_subdir_preserves_indexed_notes_and_recovery_prunes_deleted() {
        use std::os::unix::fs::PermissionsExt;

        let d = tempfile::tempdir().unwrap();
        let (e, vault) = engine(d.path());
        let locked_dir = vault.join("01-Cours/Priv");
        std::fs::create_dir_all(&locked_dir).unwrap();
        std::fs::write(vault.join("01-Cours/Keep.md"), "# Keep\nMot-clé persistant.\n").unwrap();
        std::fs::write(locked_dir.join("Hidden.md"), "# Hidden\nMot-clé sous-dossier protégé.\n").unwrap();
        std::fs::write(vault.join("01-Cours/Temp.md"), "# Temp\nMot-clé temporaire.\n").unwrap();

        assert_eq!(e.reindex(Some("main")).unwrap(), 3);
        let root_str = vault.to_string_lossy().into_owned();
        assert!(e.queue.is_search_scan_complete("main", &root_str).unwrap());

        // Rend le sous-dossier illisible et supprime Temp.md.
        std::fs::set_permissions(&locked_dir, std::fs::Permissions::from_mode(0o000)).unwrap();
        let rx = e.subscribe();
        let res = e.reindex(Some("main"));
        // Restaure les permissions avant toute assertion pour garantir le nettoyage du tempdir.
        let _ = std::fs::set_permissions(&locked_dir, std::fs::Permissions::from_mode(0o755));
        res.unwrap();

        // La note du sous-dossier illisible ne doit PAS avoir été purgée de l'index.
        assert_eq!(e.queue.search_scoped("protégé", Some("main"), None, 5).unwrap().len(), 1);
        assert!(
            rx.try_iter()
                .any(|ev| matches!(ev, vk_types::Event::Log { level, message, .. } if level == "warn" && message.contains("incomplète"))),
            "un avertissement de fraîcheur dégradée doit être émis"
        );

        // Une fois l'accès restauré et Temp.md supprimé, la réindexation ne retire QUE Temp.md.
        std::fs::remove_file(vault.join("01-Cours/Temp.md")).unwrap();
        assert_eq!(e.reindex(Some("main")).unwrap(), 1);
        assert!(e.search("temporaire", Some("main"), 5).unwrap().is_empty());
        assert_eq!(e.search("protégé", Some("main"), 5).unwrap().len(), 1);
        assert_eq!(e.search("persistant", Some("main"), 5).unwrap().len(), 1);
    }

    #[test]
    fn vk57_partial_index_without_scan_complete_resumes_full_scan_on_search() {
        let d = tempfile::tempdir().unwrap();
        let (e, vault) = engine(d.path());
        std::fs::write(vault.join("01-Cours/Alpha.md"), "# Alpha\nPremière note déjà indexée.\n").unwrap();
        std::fs::write(vault.join("01-Cours/Beta.md"), "# Beta\nSeconde note manquée après interruption.\n").unwrap();

        // Simule un index partiel (1 note insérée, mais marqueur scan_complete absent).
        e.queue
            .index_note(&NoteDoc {
                vault: "main",
                path: "01-Cours/Alpha",
                title: "Alpha",
                tags: &[],
                body: "Première note déjà indexée.",
                fingerprint: "fp-alpha",
            })
            .unwrap();
        let root_str = vault.to_string_lossy().into_owned();
        assert_eq!(e.queue.indexed_count(Some("main")).unwrap(), 1);
        assert!(!e.queue.is_search_scan_complete("main", &root_str).unwrap());

        // `index_written` ne doit pas compléter artificiellement un scan inachevé.
        e.index_written("main", &["01-Cours/Beta.md".into()]);
        assert!(!e.queue.is_search_scan_complete("main", &root_str).unwrap());

        // `search` détecte que le scan complet manque, relance la réindexation et trouve Beta.
        let hits = e.search("interruption", Some("main"), 5).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].path, "01-Cours/Beta");
        assert!(e.queue.is_search_scan_complete("main", &root_str).unwrap());
    }

    #[test]
    fn vk24_embeddings_respect_provider_global_and_thermal_pause_while_fts_stays_available() {
        let d = tempfile::tempdir().unwrap();
        let (e, vault) = engine_with_embed(d.path(), "http://127.0.0.1:11434", "nomic-embed-text");
        std::fs::write(vault.join("01-Cours/Algo.md"), "# Algorithmes\nComplexité amortie et graphes.\n").unwrap();

        let mock = MockEmbedBackend::new();
        mock.register("http://127.0.0.1:11434", Some("sha256:d1"), |_| vec![1.0, 0.0]);

        // 1. Pause fournisseur : 0 appel d'embedding sur reindex et search, FTS5 reste actif.
        e.set_pause(PauseScope::Provider("local".into()), true).unwrap();
        e.reindex_with(Some("main"), &mock).unwrap();
        assert_eq!(mock.calls(), 0);
        let hits = e.search_with("amortie", Some("main"), 5, &mock).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(mock.calls(), 0);
        e.set_pause(PauseScope::Provider("local".into()), false).unwrap();

        // 2. Régime nominal : l'embedding est calculé pour la note.
        e.reindex_with(Some("main"), &mock).unwrap();
        assert_eq!(mock.calls(), 1);
        mock.reset_calls();

        // 3. Pause globale : 0 appel d'embedding sur reindex et search, FTS5 reste actif.
        e.set_pause(PauseScope::Global, true).unwrap();
        std::fs::write(vault.join("01-Cours/Graphes.md"), "# Graphes\nParcours en largeur BFS.\n").unwrap();
        e.reindex_with(Some("main"), &mock).unwrap();
        assert_eq!(mock.calls(), 0);
        let hits = e.search_with("largeur", Some("main"), 5, &mock).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(mock.calls(), 0);
        e.set_pause(PauseScope::Global, false).unwrap();

        // 4. Régime thermique critique (`local_llm_paused == true`) : 0 appel, FTS5 reste actif.
        let crit = SystemSample {
            thermal: ThermalLevel::Critical,
            cpu_load: None,
            power: PowerSource::Ac,
            battery_percent: None,
            logical_cores: Some(8),
        };
        e.set_system_probe(Box::new(SimulatedProbe::new(vec![crit])));
        e.thermal_tick_at(1_000).unwrap();
        assert!(e.thermal_status().throttle.local_llm_paused);

        e.reindex_with(Some("main"), &mock).unwrap();
        assert_eq!(mock.calls(), 0);
        let hits = e.search_with("amortie", Some("main"), 5, &mock).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(mock.calls(), 0);
    }

    #[test]
    fn vk77_embedding_origin_isolates_same_model_across_servers_and_digests() {
        let d = tempfile::tempdir().unwrap();
        let url_a = "http://127.0.0.1:11434";
        let url_b = "http://127.0.0.1:11435";
        let (e, vault) = engine_with_embed(d.path(), url_a, "nomic-embed-text");
        std::fs::write(vault.join("01-Cours/Alpha.md"), "# Alpha\nSujet physique quantique.\n").unwrap();
        std::fs::write(vault.join("01-Cours/Beta.md"), "# Beta\nSujet chimie organique.\n").unwrap();

        let mock = MockEmbedBackend::new();
        // Serveur A : Alpha = [1, 0], Beta = [0, 1], requête -> [1, 0] (favorise Alpha).
        mock.register(url_a, Some("sha256:aaa"), |txt| if txt.contains("Beta") { vec![0.0, 1.0] } else { vec![1.0, 0.0] });
        // Serveur B : même nom de modèle, mêmes dimensions, espace inversé : Beta = [1, 0], Alpha = [0, 1], requête -> [1, 0] (favorise Beta).
        mock.register(url_b, Some("sha256:bbb"), |txt| if txt.contains("Alpha") { vec![0.0, 1.0] } else { vec![1.0, 0.0] });

        // 1. Indexation initiale sur serveur A : 2 embeddings calculés.
        e.reindex_with(Some("main"), &mock).unwrap();
        assert_eq!(mock.calls(), 2);
        // 2. Réindexation sur la même origine : réutilisation complète (0 nouvel appel).
        mock.reset_calls();
        e.reindex_with(Some("main"), &mock).unwrap();
        assert_eq!(mock.calls(), 0);

        // 3. Bascule du profil sur serveur B SANS réindexation : la recherche bascule en FTS5 pur
        //    (aucun embedding pour l'origine B -> 0 appel d'embedding, jamais de mélange avec A).
        let mut p = e.profile();
        p.providers.iter_mut().find(|pr| pr.id == "local").unwrap().base_url = Some(url_b.into());
        e.set_profile(p).unwrap();

        mock.reset_calls();
        let fts_only = e.search_with("sujet physique", Some("main"), 5, &mock).unwrap();
        assert_eq!(mock.calls(), 0, "aucun appel d'embedding tant que l'origine B n'est pas indexée");
        assert_eq!(fts_only.len(), 1);
        assert_eq!(fts_only[0].path, "01-Cours/Alpha");

        // 4. Réindexation sur serveur B : reconstruit les 2 embeddings sous la nouvelle origine.
        mock.reset_calls();
        e.reindex_with(Some("main"), &mock).unwrap();
        assert_eq!(mock.calls(), 2);

        // 5. Recherche sémantique sur serveur B : utilise uniquement les vecteurs de B (Beta remonte en tête).
        mock.reset_calls();
        let sem_hits = e.search_with("requete purement semantique", Some("main"), 5, &mock).unwrap();
        assert_eq!(mock.calls(), 1);
        assert!(!sem_hits.is_empty());
        assert_eq!(sem_hits[0].path, "01-Cours/Beta");
    }
}
