//! Recherche plein texte locale (SQLite FTS5) — port de `kb/search.py`.
//!
//! L'index est un **cache reconstructible** : la source de vérité reste les
//! fichiers Markdown du coffre. Il vit dans la base interne de Vault Keeper
//! (jamais dans un coffre : la recherche n'écrit rien chez l'utilisateur).
//!
//! - `notes_fts` : table virtuelle FTS5 (`porter unicode61`, comme en Python).
//! - `notes_fts_meta` : empreinte par note pour la réindexation incrémentale.

use super::{e, Queue};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::BTreeSet;
use vk_types::VkResult;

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
    /// recherche), en une transaction. Renvoie le nombre de lignes modifiées.
    pub fn rename_vault(&self, old: &str, new: &str) -> VkResult<usize> {
        let mut c = self.c();
        let tx = c.transaction().map_err(e)?;
        let mut n = 0;
        for table in ["jobs", "undo", "purges", "notes_fts_meta", "notes_fts"] {
            n += tx.execute(&format!("UPDATE {table} SET vault=?2 WHERE vault=?1"), [old, new]).map_err(e)?;
        }
        tx.commit().map_err(e)?;
        Ok(n)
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

    /// Nombre de notes indexées (tous coffres, ou un seul).
    pub fn indexed_count(&self, vault: Option<&str>) -> VkResult<usize> {
        let n: i64 = self
            .c()
            .query_row("SELECT COUNT(*) FROM notes_fts_meta WHERE (?1 IS NULL OR vault=?1)", params![vault], |r| r.get(0))
            .map_err(e)?;
        Ok(n as usize)
    }

    /// Recherche plein texte (BM25, titre pondéré, extraits en contexte).
    /// Une saisie vide ou sans terme exploitable renvoie une liste vide.
    pub fn search(&self, query: &str, vault: Option<&str>, limit: usize) -> VkResult<Vec<SearchHit>> {
        let fts = sanitize_fts_query(query);
        if fts == "\"\"" {
            return Ok(vec![]);
        }
        let sql = format!(
            "SELECT vault, path, title, snippet(notes_fts, 4, '>>> ', ' <<<', '...', 25), bm25(notes_fts, {BM25_WEIGHTS}) AS rank
             FROM notes_fts
             WHERE notes_fts MATCH ?1 AND (?2 IS NULL OR vault = ?2)
             ORDER BY rank LIMIT ?3"
        );
        let c = self.c();
        let mut st = c.prepare(&sql).map_err(e)?;
        let rows = st
            .query_map(params![fts, vault, limit as i64], |r| {
                Ok(SearchHit { vault: r.get(0)?, path: r.get(1)?, title: r.get(2)?, snippet: r.get(3)?, score: -r.get::<_, f64>(4)? })
            })
            .map_err(e)?;
        rows.collect::<Result<_, _>>().map_err(e)
    }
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
}
