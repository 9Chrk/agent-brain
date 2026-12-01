//! Recherche plein texte locale (SQLite FTS5) — port de `kb/search.py`.
//!
//! L'index est un **cache reconstructible** : la source de vérité reste les
//! fichiers Markdown du coffre. Il vit dans la base interne de Vault Keeper
//! (jamais dans un coffre : la recherche n'écrit rien chez l'utilisateur).
//!
//! - `notes_fts` : table virtuelle FTS5 (`porter unicode61`, comme en Python).
//! - `notes_fts_meta` : empreinte par note pour la réindexation incrémentale.

use super::{e, sha256_hex, Queue};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use std::collections::BTreeSet;
use vk_types::{VkError, VkResult};

pub(crate) const SEARCH_SCHEMA: &str = r#"
CREATE VIRTUAL TABLE IF NOT EXISTS notes_fts USING fts5(
  vault UNINDEXED,
  path UNINDEXED,
  title,
  tags,
  body,
  tokenize = 'porter unicode61'
);
CREATE TABLE IF NOT EXISTS notes_fts_meta (
  vault TEXT NOT NULL,
  path TEXT NOT NULL,
  fingerprint TEXT NOT NULL,
  fts_rowid INTEGER NOT NULL,
  PRIMARY KEY (vault, path)
);
CREATE TABLE IF NOT EXISTS note_embeddings (
  vault TEXT NOT NULL,
  path TEXT NOT NULL,
  model TEXT NOT NULL,
  origin TEXT NOT NULL DEFAULT '',
  dims INTEGER NOT NULL,
  vec BLOB NOT NULL,
  fingerprint TEXT NOT NULL,
  PRIMARY KEY (vault, path)
);
"#;

/// Pondération BM25 par colonne (vault, path, title, tags, body) : un mot dans
/// le titre pèse plus que dans le corps.
const BM25_WEIGHTS: &str = "0.0, 0.0, 5.0, 2.0, 1.0";

/// Une note à indexer (champs déjà extraits du Markdown par l'appelant).
#[derive(Debug, Clone)]
pub struct NoteDoc<'a> {
    pub vault: &'a str,
    /// Chemin relatif au coffre (sans extension, comme `Vault::iter_notes`).
    pub path: &'a str,
    pub title: &'a str,
    pub tags: &'a [String],
    pub body: &'a str,
    /// Empreinte du contenu (sha256) : identique ⇒ note ignorée.
    pub fingerprint: &'a str,
}

/// Un résultat de recherche.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SearchHit {
    pub vault: String,
    pub path: String,
    pub title: String,
    /// Extrait en contexte, mots trouvés entre `>>> ` et ` <<<`.
    pub snippet: String,
    /// Pertinence BM25, **plus grand = meilleur** (opposé de `rank` FTS5).
    pub score: f64,
}

/// Transforme une saisie libre en requête FTS5 sûre : jamais d'erreur de
/// syntaxe. Chaque mot est nettoyé (lettres, chiffres, `_`, `-`, accents),
/// gardé s'il fait au moins 2 caractères, cité puis suffixé `*` (préfixe) ;
/// les termes sont reliés par `AND`. Aucun terme ⇒ `""` (aucun résultat).
pub fn sanitize_fts_query(query: &str) -> String {
    let terms: Vec<String> = query
        .split_whitespace()
        .filter_map(|w| {
            let cleaned: String =
                w.chars().filter(|&c| c.is_alphanumeric() || c == '_' || c == '-' || ('\u{C0}'..='\u{FF}').contains(&c)).collect();
            let cleaned = cleaned.trim_matches('-');
            (cleaned.chars().count() >= 2).then(|| format!("\"{cleaned}\"*"))
        })
        .collect();
    if terms.is_empty() {
        "\"\"".into()
    } else {
        terms.join(" AND ")
    }
}

fn remove_row(conn: &Connection, vault: &str, path: &str) -> VkResult<bool> {
    let rowid: Option<i64> = conn
        .query_row("SELECT fts_rowid FROM notes_fts_meta WHERE vault=?1 AND path=?2", params![vault, path], |r| r.get(0))
        .optional()
        .map_err(e)?;
    conn.execute("DELETE FROM note_embeddings WHERE vault=?1 AND path=?2", params![vault, path]).map_err(e)?;
    let Some(rowid) = rowid else { return Ok(false) };
    conn.execute("DELETE FROM notes_fts WHERE rowid=?1", [rowid]).map_err(e)?;
    conn.execute("DELETE FROM notes_fts_meta WHERE vault=?1 AND path=?2", params![vault, path]).map_err(e)?;
    Ok(true)
}

impl Queue {
    /// Indexe (ou met à jour) une note. `Ok(false)` si l'empreinte est
    /// inchangée (rien n'est réécrit), `Ok(true)` si l'index a changé.
    pub fn index_note(&self, n: &NoteDoc<'_>) -> VkResult<bool> {
        let mut c = self.c();
        let known: Option<String> = c
            .query_row("SELECT fingerprint FROM notes_fts_meta WHERE vault=?1 AND path=?2", params![n.vault, n.path], |r| r.get(0))
            .optional()
            .map_err(e)?;
        if known.as_deref() == Some(n.fingerprint) {
            return Ok(false);
        }
        let tx = c.transaction().map_err(e)?;
        remove_row(&tx, n.vault, n.path)?;
        tx.execute(
            "INSERT INTO notes_fts(vault, path, title, tags, body) VALUES (?1,?2,?3,?4,?5)",
            params![n.vault, n.path, n.title, n.tags.join(" "), n.body],
        )
        .map_err(e)?;
        let rowid = tx.last_insert_rowid();
        tx.execute(
            "INSERT INTO notes_fts_meta(vault, path, fingerprint, fts_rowid) VALUES (?1,?2,?3,?4)",
            params![n.vault, n.path, n.fingerprint, rowid],
        )
        .map_err(e)?;
        tx.commit().map_err(e)?;
        Ok(true)
    }

    /// Renomme un coffre dans toute la base (jobs, journal d'annulation, purges, index de
    /// recherche, embeddings et payloads JSON sérialisés), en une transaction `IMMEDIATE`
    /// avec intention de reprise enregistrée dans `meta('pending_vault_rename')`.
    pub fn rename_vault(&self, old: &str, new: &str) -> VkResult<usize> {
        self.rename_vault_with_intent(old, new, true)
    }

    /// Renomme un coffre dans toute la base dans une transaction `IMMEDIATE`.
    /// Si `record_intent` vaut `true`, enregistre `meta('pending_vault_rename')` avant
    /// les mutations pour permettre une reprise atomique en cas de crash.
    pub fn rename_vault_with_intent(&self, old: &str, new: &str, record_intent: bool) -> VkResult<usize> {
        if old == new {
            return Ok(0);
        }
        let mut c = self.c();
        let tx = c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(e)?;
        if record_intent {
            let intent = serde_json::json!({ "old": old, "new": new }).to_string();
            tx.execute("INSERT OR REPLACE INTO meta(key,value) VALUES('pending_vault_rename', ?1)", [intent]).map_err(e)?;
        }

        // Réécrit `undo.entry` JSON tant que `undo.vault` porte encore `old`.
        let undo_rows: Vec<(i64, String)> = {
            let mut st = tx.prepare("SELECT id, entry FROM undo WHERE vault=?1").map_err(e)?;
            let rows = st.query_map([old], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))).map_err(e)?;
            rows.collect::<Result<_, _>>().map_err(e)?
        };
        for (id, entry) in undo_rows {
            if let Ok(mut val) = serde_json::from_str::<serde_json::Value>(&entry) {
                if val.get("vault").and_then(|v| v.as_str()) == Some(old) {
                    val["vault"] = serde_json::Value::String(new.to_string());
                    let updated = serde_json::to_string(&val).map_err(|err| VkError::Other(err.to_string()))?;
                    tx.execute("UPDATE undo SET entry=?2 WHERE id=?1", params![id, updated]).map_err(e)?;
                }
            }
        }

        let mut n = 0;
        for table in ["jobs", "undo", "purges", "notes_fts_meta", "notes_fts", "note_embeddings"] {
            n += tx.execute(&format!("UPDATE {table} SET vault=?2 WHERE vault=?1"), [old, new]).map_err(e)?;
        }

        // Renomme / nettoie le curseur de scan FTS `search_scan:<old>`.
        let old_scan_key = format!("search_scan:{old}");
        let old_scan_val: Option<String> =
            tx.query_row("SELECT value FROM meta WHERE key=?1", [&old_scan_key], |r| r.get(0)).optional().map_err(e)?;
        tx.execute("DELETE FROM meta WHERE key=?1", [&old_scan_key]).map_err(e)?;
        if let Some(val) = old_scan_val {
            tx.execute("INSERT OR REPLACE INTO meta(key,value) VALUES(?1,?2)", params![format!("search_scan:{new}"), val]).map_err(e)?;
        }

        // Réécrit les artefacts contenant un identifiant de coffre sérialisé.
        let artifact_rows: Vec<(String, String, Vec<u8>)> = {
            let mut st = tx
                .prepare("SELECT job_id, key, value FROM artifacts WHERE key IN ('plan', 'write_intent', 'archive_vault', 'route')")
                .map_err(e)?;
            let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, Vec<u8>>(2)?))).map_err(e)?;
            rows.collect::<Result<_, _>>().map_err(e)?
        };
        for (job_id, key, value) in artifact_rows {
            match key.as_str() {
                "archive_vault" => {
                    if let Ok(s) = serde_json::from_slice::<String>(&value) {
                        if s == old {
                            let new_bytes = serde_json::to_vec(&new).map_err(|err| VkError::Other(err.to_string()))?;
                            tx.execute("UPDATE artifacts SET value=?3 WHERE job_id=?1 AND key=?2", params![job_id, key, new_bytes])
                                .map_err(e)?;
                        }
                    } else if std::str::from_utf8(&value) == Ok(old) {
                        tx.execute("UPDATE artifacts SET value=?3 WHERE job_id=?1 AND key=?2", params![job_id, key, new.as_bytes()])
                            .map_err(e)?;
                    }
                }
                "plan" => {
                    if let Ok(mut val) = serde_json::from_slice::<serde_json::Value>(&value) {
                        if val.get("vault").and_then(|v| v.as_str()) == Some(old) {
                            val["vault"] = serde_json::Value::String(new.to_string());
                            let new_bytes = serde_json::to_vec(&val).map_err(|err| VkError::Other(err.to_string()))?;
                            tx.execute("UPDATE artifacts SET value=?3 WHERE job_id=?1 AND key=?2", params![job_id, key, new_bytes])
                                .map_err(e)?;
                            let has_sha: bool = tx
                                .query_row(
                                    "SELECT EXISTS(SELECT 1 FROM artifacts WHERE job_id=?1 AND key='approved_plan_sha')",
                                    [&job_id],
                                    |r| r.get(0),
                                )
                                .map_err(e)?;
                            if has_sha {
                                let new_sha = sha256_hex(&new_bytes);
                                tx.execute(
                                    "UPDATE artifacts SET value=?2 WHERE job_id=?1 AND key='approved_plan_sha'",
                                    params![job_id, new_sha.as_bytes()],
                                )
                                .map_err(e)?;
                            }
                        }
                    }
                }
                "write_intent" => {
                    if let Ok(mut val) = serde_json::from_slice::<serde_json::Value>(&value) {
                        let mut changed = false;
                        if val.get("vault").and_then(|v| v.as_str()) == Some(old) {
                            val["vault"] = serde_json::Value::String(new.to_string());
                            changed = true;
                        }
                        if let Some(undos) = val.get_mut("report").and_then(|r| r.get_mut("undo")).and_then(|u| u.as_array_mut()) {
                            for entry in undos {
                                if entry.get("vault").and_then(|v| v.as_str()) == Some(old) {
                                    entry["vault"] = serde_json::Value::String(new.to_string());
                                    changed = true;
                                }
                            }
                        }
                        if changed {
                            let new_bytes = serde_json::to_vec(&val).map_err(|err| VkError::Other(err.to_string()))?;
                            tx.execute("UPDATE artifacts SET value=?3 WHERE job_id=?1 AND key=?2", params![job_id, key, new_bytes])
                                .map_err(e)?;
                        }
                    }
                }
                "route" => {
                    if let Ok(mut val) = serde_json::from_slice::<serde_json::Value>(&value) {
                        if rewrite_vault_field(&mut val, old, new) {
                            let new_bytes = serde_json::to_vec(&val).map_err(|err| VkError::Other(err.to_string()))?;
                            tx.execute("UPDATE artifacts SET value=?3 WHERE job_id=?1 AND key=?2", params![job_id, key, new_bytes])
                                .map_err(e)?;
                        }
                    }
                }
                _ => {}
            }
        }

        tx.commit().map_err(e)?;
        Ok(n)
    }

    /// Renvoie un renommage de coffre interrompu en attente de finalisation, le cas échéant.
    pub fn pending_vault_rename(&self) -> VkResult<Option<(String, String)>> {
        let Some(raw) = self.get_meta("pending_vault_rename")? else {
            return Ok(None);
        };
        let val: serde_json::Value = serde_json::from_str(&raw).map_err(|err| VkError::Other(err.to_string()))?;
        let old = val.get("old").and_then(|v| v.as_str()).ok_or_else(|| VkError::Other("pending_vault_rename invalide".into()))?;
        let new = val.get("new").and_then(|v| v.as_str()).ok_or_else(|| VkError::Other("pending_vault_rename invalide".into()))?;
        Ok(Some((old.to_string(), new.to_string())))
    }

    /// Efface l'intention de renommage une fois le profil et la base synchronisés.
    pub fn clear_pending_vault_rename(&self) -> VkResult<()> {
        self.c().execute("DELETE FROM meta WHERE key='pending_vault_rename'", []).map_err(e)?;
        Ok(())
    }

    /// Retire une note précise de l'index plein texte (purge / annulation d'une création).
    pub fn remove_note(&self, vault: &str, path: &str) -> VkResult<bool> {
        let rel = path.trim_end_matches(".md");
        let mut c = self.c();
        let tx = c.transaction().map_err(e)?;
        let removed = remove_row(&tx, vault, rel)?;
        tx.commit().map_err(e)?;
        Ok(removed)
    }

    /// Retire de l'index les notes du coffre absentes de `keep` (supprimées
    /// sur disque). Renvoie le nombre de notes retirées.
    pub fn remove_missing(&self, vault: &str, keep: &[String]) -> VkResult<usize> {
        let mut c = self.c();
        let keep: BTreeSet<&str> = keep.iter().map(String::as_str).collect();
        let indexed: Vec<String> = {
            let mut st = c.prepare("SELECT path FROM notes_fts_meta WHERE vault=?1").map_err(e)?;
            let rows = st.query_map([vault], |r| r.get::<_, String>(0)).map_err(e)?;
            rows.collect::<Result<_, _>>().map_err(e)?
        };
        let tx = c.transaction().map_err(e)?;
        let mut removed = 0;
        for p in indexed.iter().filter(|p| !keep.contains(p.as_str())) {
            removed += usize::from(remove_row(&tx, vault, p)?);
        }
        tx.commit().map_err(e)?;
        Ok(removed)
    }

    /// Indique si le scan initial d'indexation plein texte d'un coffre a été complété pour `root`.
    pub fn is_search_scan_complete(&self, vault: &str, root: &str) -> VkResult<bool> {
        Ok(self.get_meta(&format!("search_scan:{vault}"))?.as_deref() == Some(root))
    }

    /// Marque (`Some(root)`) ou invalide (`None`) la fin du scan d'indexation d'un coffre.
    pub fn set_search_scan_complete(&self, vault: &str, root: Option<&str>) -> VkResult<()> {
        let key = format!("search_scan:{vault}");
        match root {
            Some(r) => self.set_meta(&key, r),
            None => {
                self.c().execute("DELETE FROM meta WHERE key = ?1", [&key]).map_err(e)?;
                Ok(())
            }
        }
    }

    /// Drop the derived data of a vault without touching its jobs or undo journal.
    pub fn purge_search_vault(&self, vault: &str) -> VkResult<()> {
        let mut conn = self.c();
        let tx = conn.transaction().map_err(e)?;
        tx.execute("DELETE FROM notes_fts WHERE vault = ?1", [vault]).map_err(e)?;
        tx.execute("DELETE FROM notes_fts_meta WHERE vault = ?1", [vault]).map_err(e)?;
        tx.execute("DELETE FROM note_embeddings WHERE vault = ?1", [vault]).map_err(e)?;
        tx.execute("DELETE FROM meta WHERE key = ?1", [format!("search_scan:{vault}")]).map_err(e)?;
        tx.commit().map_err(e)
    }

    /// Nombre de notes indexées (tous coffres, ou un seul).
    pub fn indexed_count(&self, vault: Option<&str>) -> VkResult<usize> {
        let n: i64 = self
            .c()
            .query_row("SELECT COUNT(*) FROM notes_fts_meta WHERE (?1 IS NULL OR vault=?1)", params![vault], |r| r.get(0))
            .map_err(e)?;
        Ok(n as usize)
    }
}

fn rewrite_vault_field(val: &mut serde_json::Value, old: &str, new: &str) -> bool {
    match val {
        serde_json::Value::Object(map) => {
            let mut changed = false;
            for (k, v) in map.iter_mut() {
                if k == "vault" && v.as_str() == Some(old) {
                    *v = serde_json::Value::String(new.to_string());
                    changed = true;
                } else if rewrite_vault_field(v, old, new) {
                    changed = true;
                }
            }
            changed
        }
        serde_json::Value::Array(arr) => {
            let mut changed = false;
            for v in arr.iter_mut() {
                if rewrite_vault_field(v, old, new) {
                    changed = true;
                }
            }
            changed
        }
        _ => false,
    }
}

fn clean_token(w: &str) -> String {
    let cleaned: String =
        w.chars().filter(|&c| c.is_alphanumeric() || c == '_' || c == '-' || ('\u{C0}'..='\u{FF}').contains(&c)).collect();
    cleaned.trim_matches('-').to_string()
}

fn expand_french_term(cleaned: &str) -> String {
    let lower = cleaned.to_lowercase();
    let chars: Vec<char> = lower.chars().collect();
    if chars.len() >= 5 && lower.ends_with("eaux") {
        let singular = &cleaned[..cleaned.len() - 1];
        return format!("(\"{cleaned}\"* OR \"{singular}\"*)");
    }
    if chars.len() >= 5 && lower.ends_with("aux") {
        let stem = &cleaned[..cleaned.len() - 3];
        return format!("(\"{cleaned}\"* OR \"{stem}al\"*)");
    }
    if chars.len() >= 4 && lower.ends_with('x') {
        let singular = &cleaned[..cleaned.len() - 1];
        return format!("(\"{cleaned}\"* OR \"{singular}\"*)");
    }
    format!("\"{cleaned}\"*")
}

#[derive(Debug, Default)]
struct ParsedQuery {
    fts_expr: Option<String>,
    folders: Vec<String>,
}

fn tokenize_query(query: &str) -> Vec<(bool, String)> {
    let mut out = vec![];
    let mut chars = query.chars().peekable();
    while let Some(&ch) = chars.peek() {
        if ch.is_whitespace() {
            chars.next();
            continue;
        }
        if ch == '"' {
            chars.next();
            let mut phrase = String::new();
            let mut closed = false;
            for c in chars.by_ref() {
                if c == '"' {
                    closed = true;
                    break;
                }
                phrase.push(c);
            }
            if closed && phrase.trim().contains(' ') {
                out.push((true, phrase));
            } else {
                for w in phrase.split_whitespace() {
                    out.push((false, w.to_string()));
                }
            }
            continue;
        }
        let mut word = String::new();
        while let Some(&c) = chars.peek() {
            if c.is_whitespace() {
                break;
            }
            word.push(c);
            chars.next();
        }
        if !word.is_empty() {
            out.push((false, word));
        }
    }
    out
}

fn parse_search_query(query: &str) -> ParsedQuery {
    let tokens = tokenize_query(query);
    let mut positive: Vec<String> = vec![];
    let mut excludes: Vec<String> = vec![];
    let mut folders: Vec<String> = vec![];
    let mut pending_or = false;

    for (is_phrase, raw) in tokens {
        if is_phrase {
            let words: Vec<String> = raw.split_whitespace().map(clean_token).filter(|w| w.chars().count() >= 2).collect();
            if !words.is_empty() {
                let expr = format!("\"{}\"", words.join(" "));
                if pending_or && !positive.is_empty() {
                    let prev = positive.pop().expect("non-empty");
                    positive.push(format!("({prev} OR {expr})"));
                } else {
                    positive.push(expr);
                }
                pending_or = false;
            }
            continue;
        }
        if raw == "OR" && !positive.is_empty() {
            pending_or = true;
            continue;
        }
        if let Some(tag_raw) = raw.strip_prefix("tag:").or_else(|| raw.strip_prefix("TAG:")).or_else(|| raw.strip_prefix('#')) {
            let cleaned = clean_token(tag_raw);
            if cleaned.chars().count() >= 2 {
                positive.push(format!("tags:\"{cleaned}\"*"));
                pending_or = false;
            }
            continue;
        }
        if let Some(folder_raw) = raw.strip_prefix("folder:").or_else(|| raw.strip_prefix("dossier:")) {
            let folder: String = folder_raw
                .chars()
                .filter(|&c| c.is_alphanumeric() || matches!(c, '_' | '-' | '/' | ' ') || ('\u{C0}'..='\u{FF}').contains(&c))
                .collect();
            let folder = folder.trim_matches('/').to_string();
            if folder.chars().count() >= 2 {
                folders.push(folder);
            }
            pending_or = false;
            continue;
        }
        // Exclusion explicite `-mot` (jamais `-mot-` ni `--x`).
        if let Some(excl_raw) = raw.strip_prefix('-') {
            if !excl_raw.starts_with('-') && !excl_raw.ends_with('-') {
                let cleaned = clean_token(excl_raw);
                if cleaned.chars().count() >= 2 {
                    excludes.push(format!("\"{cleaned}\"*"));
                    pending_or = false;
                    continue;
                }
            }
        }
        let cleaned = clean_token(&raw);
        if cleaned.chars().count() >= 2 {
            let expr = expand_french_term(&cleaned);
            if pending_or && !positive.is_empty() {
                let prev = positive.pop().expect("non-empty");
                positive.push(format!("({prev} OR {expr})"));
            } else {
                positive.push(expr);
            }
            pending_or = false;
        }
    }

    let fts_expr = if positive.is_empty() {
        None
    } else {
        let mut expr = positive.join(" AND ");
        for ex in excludes {
            expr.push_str(&format!(" NOT {ex}"));
        }
        Some(expr)
    };
    ParsedQuery { fts_expr, folders }
}

fn search_scope_json(vaults: Option<&[String]>) -> VkResult<Option<String>> {
    vaults.map(serde_json::to_string).transpose().map_err(|error| vk_types::VkError::Other(error.to_string()))
}

/// Filtre par chemin de dossiers (segments entiers, insensible à la casse).
///
/// Syntaxe `folder:<seg1>/<seg2>` (ou `dossier:...`) :
/// - Retire le nom du fichier de note (dernier segment après `/`) afin de ne comparer que les dossiers parents.
/// - Une note à la racine (sans `/`) n'a aucun dossier parent et ne correspond à aucun filtre `folder:`.
/// - Correspond si les segments normalisés du filtre apparaissent comme sous-suite contiguë
///   des segments de dossier de la note (ex. `folder:Cours` correspond à `Cours/A`, `Cours/Sub/B`,
///   `Archive/Cours/C`, mais pas à `Cours-archives/Intro`, `Notes/Cours`, ni à la note racine `Cours`).
fn matches_folders(path: &str, folders: &[String]) -> bool {
    if folders.is_empty() {
        return true;
    }
    let Some((dir_part, _file)) = path.rsplit_once('/') else {
        return false;
    };
    let dir_lower = dir_part.to_lowercase();
    let dir_segs: Vec<&str> = dir_lower.split('/').filter(|s| !s.is_empty()).collect();
    if dir_segs.is_empty() {
        return false;
    }
    folders.iter().all(|folder| {
        let f_lower = folder.to_lowercase();
        let f_segs: Vec<&str> = f_lower.split('/').filter(|s| !s.is_empty()).collect();
        !f_segs.is_empty() && dir_segs.len() >= f_segs.len() && dir_segs.windows(f_segs.len()).any(|w| w == f_segs.as_slice())
    })
}

/// Explicit operators keep the exact filtering semantics of FTS.
pub fn supports_semantic_search(query: &str) -> bool {
    !query.contains('"') && !query.split_whitespace().any(|token| token == "OR" || token.contains(':') || token.starts_with(['#', '-']))
}

fn pick_snippet(body: String, title: String, tags: String) -> String {
    if body.contains(">>> ") {
        body
    } else if title.contains(">>> ") {
        title
    } else if tags.contains(">>> ") {
        format!("Tags : {tags}")
    } else {
        body
    }
}

impl Queue {
    /// Recherche plein texte (BM25, titre pondéré, extraits en contexte, facettes `tag:`/`#tag`/`folder:`,
    /// phrases `"..."`, `OR`, `-exclusion`). Une saisie vide ou sans terme exploitable renvoie une liste vide.
    pub fn search(&self, query: &str, vault: Option<&str>, limit: usize) -> VkResult<Vec<SearchHit>> {
        self.search_scoped(query, vault, None, limit)
    }

    pub fn search_scoped(
        &self,
        query: &str,
        vault: Option<&str>,
        active_vaults: Option<&[String]>,
        limit: usize,
    ) -> VkResult<Vec<SearchHit>> {
        let parsed = parse_search_query(query);
        if limit == 0 || (parsed.fts_expr.is_none() && parsed.folders.is_empty()) {
            return Ok(vec![]);
        }
        let folders: Vec<String> = parsed.folders.iter().map(|folder| folder.to_lowercase()).collect();
        let active = search_scope_json(active_vaults)?;
        let c = self.c();
        let mut hits = Vec::new();
        if let Some(fts) = parsed.fts_expr {
            let sql = format!(
                "SELECT vault, path, title,
                        snippet(notes_fts, 4, '>>> ', ' <<<', '...', 25),
                        snippet(notes_fts, 2, '>>> ', ' <<<', '...', 16),
                        snippet(notes_fts, 3, '>>> ', ' <<<', '...', 16),
                        bm25(notes_fts, {BM25_WEIGHTS}) AS rank
                 FROM notes_fts
                 WHERE notes_fts MATCH ?1 AND (?2 IS NULL OR vault = ?2)
                   AND (?3 IS NULL OR vault IN (SELECT value FROM json_each(?3)))
                 ORDER BY rank LIMIT ?4"
            );
            // Apply the Unicode-aware folder filter before counting towards the
            // result limit. A fixed prefetch can exhaust its candidates outside the folder.
            let sql_limit = if folders.is_empty() { limit.min(i64::MAX as usize) as i64 } else { -1 };
            let mut st = c.prepare(&sql).map_err(e)?;
            let mut rows = st.query(params![fts, vault, active, sql_limit]).map_err(e)?;
            while let Some(row) = rows.next().map_err(e)? {
                let path: String = row.get(1).map_err(e)?;
                if !matches_folders(&path, &folders) {
                    continue;
                }
                hits.push(SearchHit {
                    vault: row.get(0).map_err(e)?,
                    path,
                    title: row.get(2).map_err(e)?,
                    snippet: pick_snippet(row.get(3).map_err(e)?, row.get(4).map_err(e)?, row.get(5).map_err(e)?),
                    score: -row.get::<_, f64>(6).map_err(e)?,
                });
                if hits.len() == limit {
                    break;
                }
            }
            return Ok(hits);
        }

        let mut st = c
            .prepare(
                "SELECT vault, path, title, substr(body, 1, 180) FROM notes_fts
             WHERE (?1 IS NULL OR vault = ?1) AND (?2 IS NULL OR vault IN (SELECT value FROM json_each(?2)))
             ORDER BY path ASC",
            )
            .map_err(e)?;
        let mut rows = st.query(params![vault, active]).map_err(e)?;
        while let Some(row) = rows.next().map_err(e)? {
            let path: String = row.get(1).map_err(e)?;
            if !matches_folders(&path, &folders) {
                continue;
            }
            hits.push(SearchHit {
                vault: row.get(0).map_err(e)?,
                path,
                title: row.get(2).map_err(e)?,
                snippet: row.get(3).map_err(e)?,
                score: 1.0,
            });
            if hits.len() == limit {
                break;
            }
        }
        Ok(hits)
    }

    /// Enregistre ou met à jour l'embedding vectoriel d'une note (opt-in local).
    pub fn upsert_embedding(&self, vault: &str, path: &str, model: &str, vec: &[f32], fingerprint: &str) -> VkResult<()> {
        self.upsert_embedding_with_origin(vault, path, model, "", vec, fingerprint)
    }

    /// Enregistre ou met à jour l'embedding vectoriel d'une note en incluant son `origin`
    /// (fournisseur / point de terminaison) afin d'éviter toute collision entre espaces vectoriels.
    pub fn upsert_embedding_with_origin(
        &self,
        vault: &str,
        path: &str,
        model: &str,
        origin: &str,
        vec: &[f32],
        fingerprint: &str,
    ) -> VkResult<()> {
        let mut bytes = Vec::with_capacity(vec.len() * 4);
        for &v in vec {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        self.c()
            .execute(
                "INSERT OR REPLACE INTO note_embeddings(vault, path, model, origin, dims, vec, fingerprint) VALUES (?1,?2,?3,?4,?5,?6,?7)",
                params![vault, path, model, origin, vec.len() as i64, bytes, fingerprint],
            )
            .map_err(e)?;
        Ok(())
    }

    /// Indique si l'embedding stocké correspond déjà à ce modèle et cette empreinte.
    pub fn has_embedding(&self, vault: &str, path: &str, model: &str, fingerprint: &str) -> VkResult<bool> {
        self.has_embedding_with_origin(vault, path, model, "", fingerprint)
    }

    /// Indique si l'embedding stocké correspond déjà à ce modèle, cette origine et cette empreinte.
    pub fn has_embedding_with_origin(&self, vault: &str, path: &str, model: &str, origin: &str, fingerprint: &str) -> VkResult<bool> {
        let hit: Option<i64> = self
            .c()
            .query_row(
                "SELECT 1 FROM note_embeddings WHERE vault=?1 AND path=?2 AND model=?3 AND origin=?4 AND fingerprint=?5",
                params![vault, path, model, origin, fingerprint],
                |r| r.get(0),
            )
            .optional()
            .map_err(e)?;
        Ok(hit.is_some())
    }

    /// Nombre d'embeddings disponibles pour un modèle donné (tous coffres ou un seul).
    pub fn embedding_count(&self, vault: Option<&str>, model: &str) -> VkResult<usize> {
        self.embedding_count_with_origin(vault, model, "")
    }

    /// Nombre d'embeddings disponibles pour un modèle et une origine donnés.
    pub fn embedding_count_with_origin(&self, vault: Option<&str>, model: &str, origin: &str) -> VkResult<usize> {
        let n: i64 = self
            .c()
            .query_row(
                "SELECT COUNT(*) FROM note_embeddings WHERE model=?1 AND origin=?2 AND (?3 IS NULL OR vault=?3)",
                params![model, origin, vault],
                |r| r.get(0),
            )
            .map_err(e)?;
        Ok(n as usize)
    }

    /// Recherche sémantique par similarité cosinus sur les embeddings locaux stockés.
    pub fn semantic_search(&self, query_vec: &[f32], model: &str, vault: Option<&str>, limit: usize) -> VkResult<Vec<SearchHit>> {
        self.semantic_search_scoped(query_vec, model, vault, None, limit)
    }

    pub fn semantic_search_scoped(
        &self,
        query_vec: &[f32],
        model: &str,
        vault: Option<&str>,
        active_vaults: Option<&[String]>,
        limit: usize,
    ) -> VkResult<Vec<SearchHit>> {
        self.semantic_search_with_origin(query_vec, model, "", vault, active_vaults, limit)
    }

    /// Recherche sémantique filtrée sur un modèle et une origine (`origin`) précis.
    pub fn semantic_search_with_origin(
        &self,
        query_vec: &[f32],
        model: &str,
        origin: &str,
        vault: Option<&str>,
        active_vaults: Option<&[String]>,
        limit: usize,
    ) -> VkResult<Vec<SearchHit>> {
        if query_vec.is_empty() || limit == 0 {
            return Ok(vec![]);
        }
        let q_norm = query_vec.iter().map(|x| (*x as f64) * (*x as f64)).sum::<f64>().sqrt();
        if q_norm <= f64::EPSILON {
            return Ok(vec![]);
        }
        let active = search_scope_json(active_vaults)?;
        let c = self.c();
        let mut st = c
            .prepare(
                "SELECT e.vault, e.path, e.vec, COALESCE(f.title, e.path), COALESCE(substr(f.body, 1, 180), '')
                 FROM note_embeddings e
                 LEFT JOIN notes_fts f ON f.vault = e.vault AND f.path = e.path
                 WHERE e.model = ?1 AND e.origin = ?2 AND e.dims = ?3 AND (?4 IS NULL OR e.vault = ?4)
                   AND (?5 IS NULL OR e.vault IN (SELECT value FROM json_each(?5)))",
            )
            .map_err(e)?;
        let rows = st
            .query_map(params![model, origin, query_vec.len() as i64, vault, active], |r| {
                let v: String = r.get(0)?;
                let p: String = r.get(1)?;
                let blob: Vec<u8> = r.get(2)?;
                let title: String = r.get(3)?;
                let snippet: String = r.get(4)?;
                Ok((v, p, blob, title, snippet))
            })
            .map_err(e)?;
        let mut scored: Vec<SearchHit> = vec![];
        for row in rows {
            let (v, p, blob, title, snippet) = row.map_err(e)?;
            if blob.len() != query_vec.len() * 4 {
                continue;
            }
            let mut dot = 0.0f64;
            let mut n2 = 0.0f64;
            for (chunk, &q) in blob.as_chunks::<4>().0.iter().zip(query_vec.iter()) {
                let val = f32::from_le_bytes(*chunk) as f64;
                dot += val * (q as f64);
                n2 += val * val;
            }
            let denom = q_norm * n2.sqrt();
            if denom <= f64::EPSILON {
                continue;
            }
            let sim = dot / denom;
            if sim > 0.15 {
                scored.push(SearchHit { vault: v, path: p, title, snippet, score: sim });
            }
        }
        scored.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
        scored.truncate(limit);
        Ok(scored)
    }
}

/// Fusionne deux classements (FTS5 BM25 + sémantique cosinus) via Reciprocal Rank Fusion (k = 60).
pub fn hybrid_fuse_rrf(fts: Vec<SearchHit>, sem: Vec<SearchHit>, limit: usize) -> Vec<SearchHit> {
    use std::collections::BTreeMap;
    const K: f64 = 60.0;
    let mut by_key: BTreeMap<(String, String), (SearchHit, f64)> = BTreeMap::new();
    for (rank, hit) in fts.into_iter().enumerate() {
        let key = (hit.vault.clone(), hit.path.clone());
        let rrf = 1.0 / (K + (rank as f64) + 1.0);
        by_key.insert(key, (hit, rrf * 1.15)); // légère prime au match lexical exact
    }
    for (rank, hit) in sem.into_iter().enumerate() {
        let key = (hit.vault.clone(), hit.path.clone());
        let rrf = 1.0 / (K + (rank as f64) + 1.0);
        by_key.entry(key).and_modify(|(_, sc)| *sc += rrf).or_insert((hit, rrf));
    }
    let mut merged: Vec<SearchHit> = by_key
        .into_values()
        .map(|(mut hit, sc)| {
            hit.score = sc * 100.0;
            hit
        })
        .collect();
    merged.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    merged.truncate(limit);
    merged
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renommer_un_coffre_suit_dans_l_index() {
        let q = Queue::open_in_memory().unwrap();
        assert!(add(&q, "main", "a.md", "Titre", &[], "graphe dense", "f1"));
        assert!(q.rename_vault("main", "etude").unwrap() >= 2);
        assert_eq!(q.search("graphe", Some("etude"), 5).unwrap().len(), 1);
        assert!(q.search("graphe", Some("main"), 5).unwrap().is_empty());
    }

    fn add(q: &Queue, vault: &str, path: &str, title: &str, tags: &[&str], body: &str, fp: &str) -> bool {
        let tags: Vec<String> = tags.iter().map(|t| t.to_string()).collect();
        q.index_note(&NoteDoc { vault, path, title, tags: &tags, body, fingerprint: fp }).unwrap()
    }

    #[test]
    fn filters_folder_and_active_vaults_before_limiting() {
        let q = Queue::open_in_memory().unwrap();
        for i in 0..70 {
            add(&q, "active", &format!("Autre/{i}"), "Rust", &[], "rust rust rust", "first");
        }
        add(&q, "retire", "Études/Ancien", "Rust", &[], "rust", "previous");
        add(&q, "active", "Études/Cible", "Cours", &[], "rust", "current");
        let active = vec!["active".to_string()];
        let hits = q.search_scoped("rust folder:études", None, Some(&active), 1).unwrap();
        assert_eq!(hits[0].path, "Études/Cible");
        assert!(q.search_scoped("folder:études", Some("retire"), Some(&active), 10).unwrap().is_empty());
        q.purge_search_vault("retire").unwrap();
        assert_eq!(q.indexed_count(Some("retire")).unwrap(), 0);
    }

    #[test]
    fn sanitize_port_fidele() {
        assert_eq!(sanitize_fts_query("hello world"), "\"hello\"* AND \"world\"*");
        assert_eq!(sanitize_fts_query("  "), "\"\"");
        assert_eq!(sanitize_fts_query("a"), "\"\""); // < 2 caractères
        assert_eq!(sanitize_fts_query("-foo-"), "\"foo\"*");
        assert_eq!(sanitize_fts_query("a-b"), "\"a-b\"*");
        assert_eq!(sanitize_fts_query("\"quoted\" *star* col:val"), "\"quoted\"* AND \"star\"* AND \"colval\"*");
        assert_eq!(sanitize_fts_query("AND OR NOT"), "\"AND\"* AND \"OR\"* AND \"NOT\"*");
        assert_eq!(sanitize_fts_query("élève Müller"), "\"élève\"* AND \"Müller\"*");
        assert_eq!(sanitize_fts_query("!!! ???"), "\"\"");
    }

    #[test]
    fn saisie_libre_jamais_erreur_de_syntaxe() {
        let q = Queue::open_in_memory().unwrap();
        add(&q, "v", "n", "Titre", &[], "corps de test", "1");
        for s in [
            "\"",
            "\"unclosed",
            "-",
            "*",
            "foo:",
            "AND",
            "NEAR(",
            "a OR",
            "(x",
            "col:val",
            "^start",
            "{x}",
            "foo*bar",
            "--x",
            "'; DROP TABLE notes_fts; --",
            "é",
            "",
            "   ",
        ] {
            q.search(s, None, 5).unwrap_or_else(|er| panic!("{s:?} : {er}"));
        }
        assert_eq!(q.search("", None, 5).unwrap().len(), 0);
        // Les mots d'opérateur sont des termes ordinaires (pas de syntaxe FTS).
        assert_eq!(q.search("corps AND test", None, 5).unwrap().len(), 0);
    }

    #[test]
    fn accents_prefixes_et_extraits() {
        let q = Queue::open_in_memory().unwrap();
        add(&q, "v", "cours/groupes", "Théorie des groupes", &["maths"], "Un groupe abélien est commutatif.", "1");
        for s in ["theorie", "GROUP", "abélien", "abelien", "commut"] {
            assert_eq!(q.search(s, None, 5).unwrap().len(), 1, "{s}");
        }
        let h = &q.search("abelien", None, 5).unwrap()[0];
        assert!(h.snippet.contains(">>> "), "{}", h.snippet);
        assert_eq!((h.vault.as_str(), h.path.as_str()), ("v", "cours/groupes"));
        // Les colonnes vault/path ne sont pas indexées ; les tags le sont.
        assert!(q.search("cours", None, 5).unwrap().is_empty());
        assert_eq!(q.search("maths", None, 5).unwrap().len(), 1);
    }

    #[test]
    fn classement_titre_prioritaire_et_filtre_coffre() {
        let q = Queue::open_in_memory().unwrap();
        add(&q, "a", "corps", "Autre sujet", &[], "rust rust rust rust", "1");
        add(&q, "a", "titre", "Rust", &[], "rien à voir", "2");
        add(&q, "b", "ailleurs", "Rust avancé", &[], "x", "3");
        let all = q.search("rust", None, 10).unwrap();
        assert_eq!(all.len(), 3);
        assert_ne!(all[0].path, "corps", "le titre doit peser plus que le corps : {all:?}");
        assert!(all[0].score >= all[1].score && all[1].score >= all[2].score);
        assert!(all[0].score > 0.0);
        let only_b = q.search("rust", Some("b"), 10).unwrap();
        assert_eq!(only_b.len(), 1);
        assert_eq!(only_b[0].vault, "b");
        assert_eq!(q.search("rust", None, 2).unwrap().len(), 2);
    }

    #[test]
    fn reindexation_incrementale() {
        let q = Queue::open_in_memory().unwrap();
        assert!(add(&q, "v", "n", "Alpha", &[], "premier", "h1"));
        assert!(!add(&q, "v", "n", "Alpha", &[], "premier", "h1"), "empreinte identique : ignorée");
        assert!(add(&q, "v", "n", "Alpha", &[], "second", "h2"));
        assert_eq!(q.indexed_count(None).unwrap(), 1);
        assert!(q.search("premier", None, 5).unwrap().is_empty(), "l'ancienne version a disparu");
        assert_eq!(q.search("second", None, 5).unwrap().len(), 1);
        add(&q, "v", "m", "Beta", &[], "autre", "h3");
        add(&q, "w", "m", "Beta", &[], "autre", "h3");
        assert_eq!(q.remove_missing("v", &["m".to_string()]).unwrap(), 1);
        assert!(q.search("second", None, 5).unwrap().is_empty());
        assert_eq!(q.indexed_count(Some("v")).unwrap(), 1);
        assert_eq!(q.indexed_count(Some("w")).unwrap(), 1, "l'autre coffre n'est pas touché");
        assert_eq!(q.remove_missing("v", &["m".to_string()]).unwrap(), 0);
    }

    #[test]
    fn facettes_francais_et_extraits_titre_tags() {
        let q = Queue::open_in_memory().unwrap();
        add(&q, "v", "01-Cours/reseaux", "Réseaux informatiques", &["info", "tcp"], "Architecture du réseau local.", "f1");
        add(&q, "v", "02-Projets/rust", "Guide Rust", &["code", "rust"], "Mémoire sans ramasse-miettes.", "f2");
        add(&q, "v", "01-Cours/journal", "Journal de bord", &["perso"], "Notes quotidiennes.", "f3");

        // Pluriel français -eaux -> -eau et -aux -> -al
        assert_eq!(q.search("réseaux", None, 5).unwrap().len(), 1);
        assert_eq!(q.search("journaux", None, 5).unwrap().len(), 1);

        // Facettes tag:, #tag et folder:
        assert_eq!(q.search("tag:tcp", None, 5).unwrap().len(), 1);
        assert_eq!(q.search("#rust", None, 5).unwrap().len(), 1);
        assert_eq!(q.search("folder:01-Cours", None, 10).unwrap().len(), 2);
        assert_eq!(q.search("folder:01-Cours réseau", None, 5).unwrap().len(), 1);

        // Phrase exacte, OR et exclusion
        assert_eq!(q.search("\"réseau local\"", None, 5).unwrap().len(), 1);
        assert_eq!(q.search("tcp OR rust", None, 5).unwrap().len(), 2);
        assert_eq!(q.search("tag:info -guide", None, 5).unwrap().len(), 1);
        assert_eq!(q.search("rust -ramasse", None, 5).unwrap().len(), 0);

        // Extrait mis en avant même si le mot n'est que dans les tags ou le titre
        let by_tag = &q.search("tcp", None, 5).unwrap()[0];
        assert!(by_tag.snippet.contains(">>> "), "{}", by_tag.snippet);
        let by_title = &q.search("Guide", None, 5).unwrap()[0];
        assert!(by_title.snippet.contains(">>> "), "{}", by_title.snippet);
    }

    #[test]
    fn embeddings_locaux_et_fusion_hybride_rrf() {
        let q = Queue::open_in_memory().unwrap();
        add(&q, "v", "01-Cours/crypto", "Cryptographie", &["secu"], "Chiffrement asymétrique RSA.", "fp1");
        add(&q, "v", "01-Cours/cuisine", "Recette pâtes", &["perso"], "Eau bouillante et basilic.", "fp2");
        q.upsert_embedding("v", "01-Cours/crypto", "nomic-embed-text", &[1.0, 0.0, 0.0], "fp1").unwrap();
        q.upsert_embedding("v", "01-Cours/cuisine", "nomic-embed-text", &[0.0, 1.0, 0.0], "fp2").unwrap();
        assert!(q.has_embedding("v", "01-Cours/crypto", "nomic-embed-text", "fp1").unwrap());
        assert_eq!(q.embedding_count(Some("v"), "nomic-embed-text").unwrap(), 2);

        let sem = q.semantic_search(&[0.95, 0.05, 0.0], "nomic-embed-text", Some("v"), 5).unwrap();
        assert_eq!(sem.len(), 1);
        assert_eq!(sem[0].path, "01-Cours/crypto");

        let fts = q.search("RSA", Some("v"), 5).unwrap();
        let fused = hybrid_fuse_rrf(fts, sem, 5);
        assert_eq!(fused[0].path, "01-Cours/crypto");
    }

    #[test]
    fn rename_vault_rewrites_json_artifacts_undo_and_approved_plan_sha() {
        let q = Queue::open_in_memory().unwrap();
        let (job, _) = q
            .enqueue(
                vk_types::JobKind::Ingest,
                vk_types::SourceRef { origin: vk_types::SourceKind::Drop, path: None, name: "a.md".into(), sha256: "rv1".into() },
                "default",
                Some("main"),
                0,
                1,
            )
            .unwrap();
        let plan = serde_json::json!({
            "job_id": job.id,
            "vault": "main",
            "ops": [],
            "needs_review": false,
            "confidence": 0.9,
            "rationale": "ok",
            "usage": []
        });
        let plan_bytes = serde_json::to_vec(&plan).unwrap();
        q.put_artifact(&job.id, "plan", &plan_bytes).unwrap();
        q.put_artifact(&job.id, "approved_plan_sha", sha256_hex(&plan_bytes).as_bytes()).unwrap();
        q.put_json(&job.id, "archive_vault", &"main").unwrap();
        q.put_json(
            &job.id,
            "write_intent",
            &serde_json::json!({
                "vault": "main",
                "report": { "written": [], "skipped": [], "undo": [{ "vault": "main", "path": "a.md" }] }
            }),
        )
        .unwrap();
        q.put_json(&job.id, "route", &serde_json::json!({ "Route": { "vault": "main", "folder": "Cours", "rule": "r1" } })).unwrap();
        q.record_undo(&job.id, "main", &[serde_json::json!({ "vault": "main", "path": "a.md" })]).unwrap();
        q.set_search_scan_complete("main", Some("/vault/main")).unwrap();

        q.rename_vault("main", "etude").unwrap();

        assert_eq!(q.pending_vault_rename().unwrap(), Some(("main".into(), "etude".into())));
        q.clear_pending_vault_rename().unwrap();
        assert_eq!(q.pending_vault_rename().unwrap(), None);

        // Plan & approved_plan_sha updated consistently
        let new_plan_bytes = q.get_artifact(&job.id, "plan").unwrap().unwrap();
        let new_plan: serde_json::Value = serde_json::from_slice(&new_plan_bytes).unwrap();
        assert_eq!(new_plan["vault"], "etude");
        let new_sha = String::from_utf8(q.get_artifact(&job.id, "approved_plan_sha").unwrap().unwrap()).unwrap();
        assert_eq!(new_sha, sha256_hex(&new_plan_bytes));

        // archive_vault, write_intent, route, undo, scan meta all updated
        assert_eq!(q.get_json::<String>(&job.id, "archive_vault").unwrap().as_deref(), Some("etude"));
        let wi: serde_json::Value = q.get_json(&job.id, "write_intent").unwrap().unwrap();
        assert_eq!(wi["vault"], "etude");
        assert_eq!(wi["report"]["undo"][0]["vault"], "etude");
        let route: serde_json::Value = q.get_json(&job.id, "route").unwrap().unwrap();
        assert_eq!(route["Route"]["vault"], "etude");
        let undo = q.undo_for_job(&job.id).unwrap();
        assert_eq!(undo[0].1, "etude");
        let undo_val: serde_json::Value = serde_json::from_str(&undo[0].2).unwrap();
        assert_eq!(undo_val["vault"], "etude");
        assert!(!q.is_search_scan_complete("main", "/vault/main").unwrap());
        assert!(q.is_search_scan_complete("etude", "/vault/main").unwrap());
    }

    #[test]
    fn search_scan_complete_and_purge() {
        let q = Queue::open_in_memory().unwrap();
        assert!(!q.is_search_scan_complete("v", "/root/a").unwrap());
        q.set_search_scan_complete("v", Some("/root/a")).unwrap();
        assert!(q.is_search_scan_complete("v", "/root/a").unwrap());
        assert!(!q.is_search_scan_complete("v", "/root/b").unwrap());
        q.purge_search_vault("v").unwrap();
        assert!(!q.is_search_scan_complete("v", "/root/a").unwrap());
        q.set_search_scan_complete("v", Some("/root/a")).unwrap();
        q.set_search_scan_complete("v", None).unwrap();
        assert!(!q.is_search_scan_complete("v", "/root/a").unwrap());
    }

    #[test]
    fn embeddings_isolate_by_origin() {
        let q = Queue::open_in_memory().unwrap();
        add(&q, "v", "n1", "Alpha", &[], "corps", "fp1");
        add(&q, "v", "n2", "Beta", &[], "corps", "fp2");
        q.upsert_embedding_with_origin("v", "n1", "embed-m", "ollama:local", &[1.0, 0.0], "fp1").unwrap();
        q.upsert_embedding_with_origin("v", "n2", "embed-m", "openai:remote", &[1.0, 0.0], "fp2").unwrap();

        assert!(q.has_embedding_with_origin("v", "n1", "embed-m", "ollama:local", "fp1").unwrap());
        assert!(!q.has_embedding_with_origin("v", "n1", "embed-m", "openai:remote", "fp1").unwrap());
        assert_eq!(q.embedding_count_with_origin(Some("v"), "embed-m", "ollama:local").unwrap(), 1);
        assert_eq!(q.embedding_count_with_origin(Some("v"), "embed-m", "openai:remote").unwrap(), 1);
        assert_eq!(q.embedding_count(Some("v"), "embed-m").unwrap(), 0);

        let hits = q.semantic_search_with_origin(&[1.0, 0.0], "embed-m", "ollama:local", Some("v"), None, 5).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].path, "n1");
    }

    #[test]
    fn folder_filter_matches_contiguous_directory_segments_only() {
        let f = vec!["cours".to_string()];
        assert!(matches_folders("Cours/A", &f));
        assert!(matches_folders("Cours/Sub/B", &f));
        assert!(matches_folders("Archive/Cours/C", &f));
        assert!(!matches_folders("Cours-archives/Intro", &f));
        assert!(!matches_folders("Notes/Cours", &f));
        assert!(!matches_folders("Cours", &f));

        let multi = vec!["archive/cours".to_string()];
        assert!(matches_folders("Archive/Cours/C", &multi));
        assert!(!matches_folders("Archive/Autre/Cours/C", &multi));
        assert!(!matches_folders("Cours/Archive/C", &multi));
    }
}
