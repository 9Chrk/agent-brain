//! Recherche plein texte : réindexation des coffres et requêtes.
//!
//! Lecture seule côté coffre (`Vault::iter_notes` + `Vault::read`) ; l'index vit
//! dans la base interne (`vk-queue`). Port de `rebuild_index` / `index_single_note`
//! de `kb/search.py`, mais incrémental (empreinte sha256 par note).

use crate::Engine;
use regex::Regex;
use std::sync::OnceLock;
use vk_queue::{NoteDoc, SearchHit};
use vk_types::VkResult;
use vk_vault::render::extract_meta;
use vk_vault::sha256_hex;

/// Notes générées, jamais indexées (comme `00-Index/QUALITE` en Python).
const SKIP_PREFIXES: &[&str] = &["00-Index/QUALITE", "00-Index/AUTO-INDEX"];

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

    /// Réindexe un coffre (ou tous si `None`) : ajoute/met à jour les notes
    /// modifiées, retire les notes supprimées. Renvoie le nombre de notes
    /// (ré)indexées. N'écrit jamais dans un coffre.
    pub fn reindex(&self, vault: Option<&str>) -> VkResult<usize> {
        let ids: Vec<String> = match vault {
            Some(v) => vec![v.to_string()],
            None => self.profile().vaults.iter().map(|v| v.id.clone()).collect(),
        };
        let embed_cfg = self.local_embed_cfg();
        let embed_http = embed_cfg
            .as_ref()
            .and_then(|_| vk_llm::EgressGuard::from_profile(&self.profile()).ok().map(|g| vk_llm::GuardedHttp::new(g, self.egress_sink())));
        let mut embed_ok = embed_http.is_some();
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
            let mut keep = vec![];
            for rel in v.iter_notes() {
                if SKIP_PREFIXES.iter().any(|p| rel.starts_with(p)) {
                    continue;
                }
                let Some(text) = v.read(&format!("{rel}.md"))? else { continue };
                let (title, tags, body) = extract(&rel, &text);
                let fp = sha256_hex(text.as_bytes());
                if self.queue.index_note(&NoteDoc { vault: &id, path: &rel, title: &title, tags: &tags, body: &body, fingerprint: &fp })? {
                    changed += 1;
                }
                // Embeddings locaux opt-in (best-effort : si Ollama est éteint, on bascule sur FTS5 seul).
                if embed_ok {
                    if let (Some((prov_id, base, model)), Some(http)) = (&embed_cfg, &embed_http) {
                        if !self.queue.has_embedding(&id, &rel, model, &fp).unwrap_or(false) {
                            let sample = format!("{title}\n{}\n{body}", tags.join(" "));
                            match http.embed_local_ollama(prov_id, base, model, &sample) {
                                Ok(vec) => {
                                    let _ = self.queue.upsert_embedding(&id, &rel, model, &vec, &fp);
                                }
                                Err(_) => embed_ok = false,
                            }
                        }
                    }
                }
                keep.push(rel);
            }
            changed += self.queue.remove_missing(&id, &keep)?;
            if self.profile().vault(&id).is_none_or(|cfg| cfg.root() != v.root()) {
                self.queue.purge_search_vault(&id)?;
            }
        }
        Ok(changed)
    }

    /// Recherche plein texte (et hybride FTS5 + sémantique RRF si `app.embed_model` local est actif).
    /// Si l'index est vide pour la portée demandée, il est construit paresseusement avant la requête.
    pub fn search(&self, query: &str, vault: Option<&str>, limit: usize) -> VkResult<Vec<SearchHit>> {
        let profile = self.profile();
        let active: Vec<String> = profile.vaults.iter().map(|cfg| cfg.id.clone()).collect();
        if let Some(id) = vault {
            if profile.vault(id).is_none() {
                return Err(vk_types::VkError::Config(format!("coffre inconnu : {id}")));
            }
            if self.queue.indexed_count(Some(id))? == 0 {
                self.reindex(Some(id))?;
            }
        } else {
            for id in &active {
                if self.queue.indexed_count(Some(id))? == 0 {
                    self.reindex(Some(id))?;
                }
            }
        }
        let fts_hits = self.queue.search_scoped(query, vault, Some(&active), limit)?;
        if !vk_queue::search::supports_semantic_search(query) {
            return Ok(fts_hits);
        }
        if let Some((prov_id, base, model)) = self.local_embed_cfg() {
            if self.queue.embedding_count(vault, &model).unwrap_or(0) > 0 {
                if let Ok(guard) = vk_llm::EgressGuard::from_profile(&self.profile()) {
                    let http = vk_llm::GuardedHttp::new(guard, self.egress_sink());
                    if let Ok(qvec) = http.embed_local_ollama(&prov_id, &base, &model, query) {
                        if let Ok(sem_hits) = self.queue.semantic_search_scoped(&qvec, &model, vault, Some(&active), limit) {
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
            // Index jamais construit pour ce coffre : la construction paresseuse
            // de `search` s'en chargera (sinon un index partiel passerait pour complet).
            if self.queue.indexed_count(Some(vault))? == 0 {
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

    use std::path::PathBuf;
    use std::sync::Arc;
    use vk_config::AppPaths;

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
}
