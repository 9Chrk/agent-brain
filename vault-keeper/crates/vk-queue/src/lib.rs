//! Base interne SQLite (WAL) : file de jobs, artefacts par étape (reprise),
//! pauses persistées, compteur d'usage, journal d'annulation, audit réseau.
//!
//! Invariant : ce crate ne stocke **jamais** de secret ni le contenu envoyé à
//! un fournisseur (l'audit ne garde qu'un hash). Il vit dans le dossier de
//! données de l'app, jamais dans un coffre.

// Exception de frontière : ce crate écrit la base interne.
#![allow(clippy::disallowed_methods)]

mod budget;
mod meta;

use rusqlite::{params, Connection, OptionalExtension};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use vk_types::*;

const SCHEMA: &str = r#"
PRAGMA journal_mode = WAL;
-- WAL + NORMAL : pas de corruption possible ; au pire les dernières transactions sont perdues
-- sur coupure de courant (jobs idempotents, reprise). FULL = un fsync par écriture (banc F4).
PRAGMA synchronous = NORMAL;
PRAGMA foreign_keys = ON;
CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS jobs (
  id TEXT PRIMARY KEY,
  kind TEXT NOT NULL,
  source TEXT NOT NULL,
  sha256 TEXT NOT NULL,
  state TEXT NOT NULL,
  stage TEXT NOT NULL,
  attempts INTEGER NOT NULL DEFAULT 0,
  priority INTEGER NOT NULL DEFAULT 0,
  est_tokens INTEGER NOT NULL DEFAULT 0,
  vault TEXT,
  pipeline TEXT NOT NULL,
  last_error TEXT,
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  acked_at TEXT
);
CREATE INDEX IF NOT EXISTS jobs_state ON jobs(state, priority DESC, created_at);
CREATE INDEX IF NOT EXISTS jobs_sha ON jobs(sha256);
CREATE TABLE IF NOT EXISTS artifacts (
  job_id TEXT NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
  key TEXT NOT NULL,
  value BLOB NOT NULL,
  PRIMARY KEY (job_id, key)
);
CREATE TABLE IF NOT EXISTS pauses (scope TEXT PRIMARY KEY, paused INTEGER NOT NULL, updated_at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS usage (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  provider TEXT NOT NULL, model TEXT NOT NULL,
  input_tokens INTEGER NOT NULL, output_tokens INTEGER NOT NULL, cached_tokens INTEGER NOT NULL,
  cost REAL NOT NULL, measured INTEGER NOT NULL, job_id TEXT, at TEXT NOT NULL, latency_ms INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS usage_at ON usage(provider, at);
CREATE TABLE IF NOT EXISTS usage_reservations (
  id TEXT PRIMARY KEY, provider TEXT NOT NULL, cloud INTEGER NOT NULL,
  tokens INTEGER NOT NULL, cost REAL NOT NULL, expires_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS undo (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  job_id TEXT NOT NULL, vault TEXT NOT NULL, entry TEXT NOT NULL,
  applied_at TEXT NOT NULL, reverted INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS audit (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  at TEXT NOT NULL, provider TEXT NOT NULL, host TEXT NOT NULL,
  bytes_out INTEGER NOT NULL, bytes_in INTEGER NOT NULL, tokens INTEGER NOT NULL,
  payload_sha256 TEXT NOT NULL, allowed INTEGER NOT NULL, reason TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS purges (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  at TEXT NOT NULL, job_id TEXT NOT NULL, vault TEXT,
  reverted INTEGER NOT NULL, kept INTEGER NOT NULL, archive_removed INTEGER NOT NULL
);
"#;

pub mod search;
pub use budget::{BudgetEstimate, BudgetUsage};
pub use search::{sanitize_fts_query, NoteDoc, SearchHit};

pub const SCHEMA_VERSION: i64 = 2;

pub struct Queue {
    conn: Mutex<Connection>,
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct UsageTotals {
    pub tokens: u64,
    pub cost: f64,
    pub calls: u64,
}

static ID_COUNTER: AtomicU64 = AtomicU64::new(0);

fn new_id(seed: &str) -> JobId {
    let n = ID_COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let h = Sha256::digest(format!("{seed}|{nanos}|{n}|{}", std::process::id()));
    hex::encode(&h[..8])
}

/// Migration transactionnelle et idempotente vers le schéma courant : colonne `acked_at` (v2),
/// index partiel des échecs ouverts, `meta.schema` et `PRAGMA user_version` synchronisés.
fn migrate(conn: &mut Connection) -> VkResult<()> {
    let tx = conn.transaction().map_err(e)?;
    let mut has_acked = false;
    {
        let mut st = tx.prepare("PRAGMA table_info(jobs)").map_err(e)?;
        let names = st.query_map([], |r| r.get::<_, String>(1)).map_err(e)?;
        for n in names {
            if n.map_err(e)? == "acked_at" {
                has_acked = true;
            }
        }
    }
    if !has_acked {
        tx.execute("ALTER TABLE jobs ADD COLUMN acked_at TEXT", []).map_err(e)?;
    }
    tx.execute_batch("CREATE INDEX IF NOT EXISTS jobs_failed_open ON jobs(updated_at DESC) WHERE state='failed' AND acked_at IS NULL;")
        .map_err(e)?;
    tx.execute("INSERT OR REPLACE INTO meta(key,value) VALUES('schema',?1)", [SCHEMA_VERSION.to_string()]).map_err(e)?;
    tx.pragma_update(None, "user_version", SCHEMA_VERSION).map_err(e)?;
    tx.commit().map_err(e)?;
    Ok(())
}

fn e(err: rusqlite::Error) -> VkError {
    VkError::Other(format!("sqlite: {err}"))
}

impl Queue {
    pub fn open(path: &Path) -> VkResult<Self> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).map_err(|x| VkError::Other(x.to_string()))?;
        }
        Self::init(Connection::open(path).map_err(e)?)
    }

    pub fn open_in_memory() -> VkResult<Self> {
        Self::init(Connection::open_in_memory().map_err(e)?)
    }

    fn init(mut conn: Connection) -> VkResult<Self> {
        conn.busy_timeout(std::time::Duration::from_secs(5)).map_err(e)?;
        conn.execute_batch(SCHEMA).map_err(e)?;
        conn.execute_batch(search::SEARCH_SCHEMA).map_err(e)?;
        let uv: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0)).unwrap_or(0);
        let v: Option<String> = conn.query_row("SELECT value FROM meta WHERE key='schema'", [], |r| r.get(0)).optional().map_err(e)?;
        let current = v.and_then(|s| s.parse::<i64>().ok()).unwrap_or(0).max(uv);
        if current > SCHEMA_VERSION {
            return Err(VkError::Config(format!("base v{current} plus récente que l'app (v{SCHEMA_VERSION})")));
        }
        if current < SCHEMA_VERSION || uv < SCHEMA_VERSION {
            migrate(&mut conn)?;
        }
        Ok(Self { conn: Mutex::new(conn) })
    }

    fn c(&self) -> std::sync::MutexGuard<'_, Connection> {
        self.conn.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn durable<T>(&self, operation: impl FnOnce(&mut Connection) -> VkResult<T>) -> VkResult<T> {
        let mut c = self.c();
        c.pragma_update(None, "synchronous", "FULL").map_err(e)?;
        let result = operation(&mut c);
        // Un échec de restauration conserve le niveau de durabilité le plus fort.
        let _ = c.pragma_update(None, "synchronous", "NORMAL");
        result
    }

    /// `PRAGMA data_version` : s'incrémente quand un autre processus (`vk` CLI) modifie la base SQLite.
    pub fn data_version(&self) -> VkResult<i64> {
        self.c().pragma_query_value(None, "data_version", |r| r.get(0)).map_err(e)
    }
}

/// Écrit une ligne dans un journal interne rotatif (`data_dir/logs/vk.log`), côté `vk-queue`
/// pour respecter la frontière d'écriture disque (`clippy.toml`).
pub fn append_rotating_log(path: &Path, max_bytes: u64, line: &str) {
    use std::io::Write;
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if std::fs::metadata(path).map(|m| m.len()).unwrap_or(0) >= max_bytes {
        let prev = path.with_extension("log.1");
        let _ = std::fs::rename(path, prev);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{line}");
    }
}

impl Queue {
    // ------------------------------------------------------------ jobs

    /// Ajoute un job. Déduplication : si un job non annulé existe pour le même
    /// contenu (sha256) et le même coffre, il est renvoyé avec `false`.
    pub fn enqueue(
        &self,
        kind: JobKind,
        source: SourceRef,
        pipeline: &str,
        vault: Option<&str>,
        priority: i32,
        est_tokens: u64,
    ) -> VkResult<(Job, bool)> {
        self.enqueue_at(kind, source, pipeline, vault, priority, est_tokens, Stage::Detect, JobState::Queued)
    }

    /// Comme [`Queue::enqueue`], avec étape et état initiaux (job dérivé démarrant à `Review`,
    /// créé `Paused` le temps de poser ses artefacts, puis remis en file).
    #[allow(clippy::too_many_arguments)]
    pub fn enqueue_at(
        &self,
        kind: JobKind,
        source: SourceRef,
        pipeline: &str,
        vault: Option<&str>,
        priority: i32,
        est_tokens: u64,
        stage: Stage,
        state: JobState,
    ) -> VkResult<(Job, bool)> {
        self.enqueue_with_artifacts(kind, source, pipeline, vault, priority, est_tokens, stage, state, None, &[])
    }

    /// Insertion atomique (`IMMEDIATE`) du job et de ses artefacts initiaux (`raw`, `capture_ctx`…)
    /// afin qu'aucun worker concurrent ne puisse réclamer un job `queued` sans ses données.
    /// Si `mirror_path` est fourni (watcher miroir), la déduplication porte sur `(sha256, path)`.
    #[allow(clippy::too_many_arguments)]
    pub fn enqueue_with_artifacts(
        &self,
        kind: JobKind,
        source: SourceRef,
        pipeline: &str,
        vault: Option<&str>,
        priority: i32,
        est_tokens: u64,
        stage: Stage,
        state: JobState,
        mirror_path: Option<&str>,
        artifacts: &[(&str, &[u8])],
    ) -> VkResult<(Job, bool)> {
        let mut c = self.c();
        let tx = c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(e)?;
        if let Some(existing) = Self::find_by_sha_tx(&tx, &source.sha256, vault, mirror_path)? {
            return Ok((existing, false));
        }
        let now = now_iso();
        let job = Job {
            id: new_id(&source.sha256),
            kind,
            source,
            state,
            stage,
            attempts: 0,
            priority,
            est_tokens,
            vault: vault.map(String::from),
            pipeline: pipeline.into(),
            last_error: None,
            created_at: now.clone(),
            updated_at: now,
            acked_at: None,
        };
        tx.execute(
            "INSERT INTO jobs(id,kind,source,sha256,state,stage,attempts,priority,est_tokens,vault,pipeline,last_error,created_at,updated_at)
             VALUES(?1,?2,?3,?4,?5,?6,0,?7,?8,?9,?10,NULL,?11,?11)",
            params![
                job.id,
                serde_json::to_string(&job.kind).unwrap_or_default(),
                serde_json::to_string(&job.source).unwrap_or_default(),
                job.source.sha256,
                job.state.as_str(),
                job.stage.as_str(),
                job.priority,
                job.est_tokens as i64,
                job.vault,
                job.pipeline,
                job.created_at
            ],
        )
        .map_err(e)?;
        for (k, v) in artifacts {
            tx.execute("INSERT OR REPLACE INTO artifacts(job_id,key,value) VALUES(?1,?2,?3)", params![job.id, k, v]).map_err(e)?;
        }
        tx.commit().map_err(e)?;
        Ok((job, true))
    }

    fn find_by_sha_tx(tx: &rusqlite::Transaction<'_>, sha: &str, vault: Option<&str>, mirror_path: Option<&str>) -> VkResult<Option<Job>> {
        let mut st = tx
            .prepare("SELECT * FROM jobs WHERE sha256=?1 AND state != 'cancelled' AND (vault IS ?2 OR vault IS NULL OR ?2 IS NULL)")
            .map_err(e)?;
        let rows = st.query_map(params![sha, vault], row_to_job).map_err(e)?;
        for r in rows {
            let j = r.map_err(e)?;
            if match mirror_path {
                Some(mp) => j.source.path.as_deref() == Some(mp),
                None => true,
            } {
                return Ok(Some(j));
            }
        }
        Ok(None)
    }

    pub fn get(&self, id: &str) -> VkResult<Option<Job>> {
        let c = self.c();
        let mut st = c.prepare("SELECT * FROM jobs WHERE id=?1").map_err(e)?;
        st.query_row([id], row_to_job).optional().map_err(e)
    }

    pub fn list(&self, state: Option<JobState>, limit: usize) -> VkResult<Vec<Job>> {
        let c = self.c();
        let (sql, p): (&str, Vec<String>) = match state {
            Some(s) => ("SELECT * FROM jobs WHERE state=?1 ORDER BY updated_at DESC LIMIT ?2", vec![s.as_str().into(), limit.to_string()]),
            None => ("SELECT * FROM jobs ORDER BY updated_at DESC LIMIT ?1", vec![limit.to_string()]),
        };
        let mut st = c.prepare(sql).map_err(e)?;
        let rows = st.query_map(rusqlite::params_from_iter(p.iter()), row_to_job).map_err(e)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(e)
    }

    /// Acquitte (`acked=true`, horodatage = maintenant) ou rétablit (`false`, NULL) les
    /// notifications d'échec. Seuls les jobs `failed` sont touchés ; renvoie le nombre de lignes
    /// modifiées. Paquets de 500 ids (limite de paramètres SQLite), une seule transaction.
    pub fn ack(&self, ids: &[JobId], acked: bool) -> VkResult<usize> {
        let at = acked.then(now_iso);
        let mut c = self.c();
        let tx = c.transaction().map_err(e)?;
        let mut n = 0;
        for chunk in ids.chunks(500) {
            let marks = vec!["?"; chunk.len()].join(",");
            let sql = format!("UPDATE jobs SET acked_at=?1 WHERE state='failed' AND id IN ({marks})");
            let mut p: Vec<Option<String>> = vec![at.clone()];
            p.extend(chunk.iter().map(|i| Some(i.clone())));
            n += tx.execute(&sql, rusqlite::params_from_iter(p.iter())).map_err(e)?;
        }
        tx.commit().map_err(e)?;
        Ok(n)
    }

    /// Échecs non acquittés, du plus récent au plus ancien (max 2000).
    pub fn list_open_failures(&self, limit: usize) -> VkResult<Vec<Job>> {
        let c = self.c();
        let mut st =
            c.prepare("SELECT * FROM jobs WHERE state='failed' AND acked_at IS NULL ORDER BY updated_at DESC LIMIT ?1").map_err(e)?;
        let rows = st.query_map([limit.min(2000) as i64], row_to_job).map_err(e)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(e)
    }

    /// `(ouverts, non lus)` : échecs non acquittés, dont ceux modifiés après `seen_at`
    /// (chaînes ISO UTC comparées lexicographiquement ; `None` = tout est non lu).
    pub fn failure_counts(&self, seen_at: Option<&str>) -> VkResult<(u64, u64)> {
        let (open, unseen): (i64, i64) = self
            .c()
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(CASE WHEN ?1 IS NULL OR updated_at > ?1 THEN 1 ELSE 0 END), 0)
                 FROM jobs WHERE state='failed' AND acked_at IS NULL",
                params![seen_at],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(e)?;
        Ok((open as u64, unseen as u64))
    }

    /// Horizon « lu » des notifications (date ISO), s'il existe.
    pub fn notif_seen_at(&self) -> VkResult<Option<String>> {
        self.get_meta("notif_seen_at")
    }

    pub fn set_notif_seen_at(&self, at: &str) -> VkResult<()> {
        self.set_meta("notif_seen_at", at)
    }

    /// Prochain job exécutable : `queued`, par priorité puis ancienneté (`exclude` filtré en SQL).
    pub fn next_runnable(&self, exclude: &[JobId]) -> VkResult<Option<Job>> {
        let c = self.c();
        if exclude.is_empty() {
            let mut st = c.prepare("SELECT * FROM jobs WHERE state='queued' ORDER BY priority DESC, created_at ASC LIMIT 1").map_err(e)?;
            return st.query_row([], row_to_job).optional().map_err(e);
        }
        let marks = vec!["?"; exclude.len().min(900)].join(",");
        let sql = format!("SELECT * FROM jobs WHERE state='queued' AND id NOT IN ({marks}) ORDER BY priority DESC, created_at ASC LIMIT 1");
        let mut st = c.prepare(&sql).map_err(e)?;
        st.query_row(rusqlite::params_from_iter(exclude.iter().take(900)), row_to_job).optional().map_err(e)
    }

    /// Réclame atomiquement (`IMMEDIATE`) le prochain job `queued` et le passe `running`.
    pub fn claim_next_runnable(&self, exclude: &[JobId]) -> VkResult<Option<Job>> {
        let mut c = self.c();
        let tx = c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(e)?;
        let picked = if exclude.is_empty() {
            tx.query_row("SELECT * FROM jobs WHERE state='queued' ORDER BY priority DESC, created_at ASC LIMIT 1", [], row_to_job)
                .optional()
                .map_err(e)?
        } else {
            let marks = vec!["?"; exclude.len().min(900)].join(",");
            let sql =
                format!("SELECT * FROM jobs WHERE state='queued' AND id NOT IN ({marks}) ORDER BY priority DESC, created_at ASC LIMIT 1");
            tx.query_row(&sql, rusqlite::params_from_iter(exclude.iter().take(900)), row_to_job).optional().map_err(e)?
        };
        let Some(mut job) = picked else { return Ok(None) };
        let now = now_iso();
        tx.execute("UPDATE jobs SET state='running', updated_at=?1, acked_at=NULL WHERE id=?2 AND state='queued'", params![now, job.id])
            .map_err(e)?;
        tx.commit().map_err(e)?;
        job.state = JobState::Running;
        job.updated_at = now;
        job.acked_at = None;
        Ok(Some(job))
    }

    /// Prochain job `queued` aux étapes gratuites (avant `Classify`) : ne dépend pas de la
    /// fenêtre des jobs récents (pas de famine en pause globale).
    pub fn next_free_runnable(&self) -> VkResult<Option<Job>> {
        let c = self.c();
        let mut st = c
            .prepare(
                "SELECT * FROM jobs WHERE state='queued' AND stage IN ('detect','convert','archive','redact') \
                 ORDER BY priority DESC, created_at ASC LIMIT 1",
            )
            .map_err(e)?;
        st.query_row([], row_to_job).optional().map_err(e)
    }

    /// Réclame atomiquement (`IMMEDIATE`) le prochain job aux étapes gratuites.
    pub fn claim_next_free_runnable(&self) -> VkResult<Option<Job>> {
        let mut c = self.c();
        let tx = c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(e)?;
        let picked = tx
            .query_row(
                "SELECT * FROM jobs WHERE state='queued' AND stage IN ('detect','convert','archive','redact') \
                 ORDER BY priority DESC, created_at ASC LIMIT 1",
                [],
                row_to_job,
            )
            .optional()
            .map_err(e)?;
        let Some(mut job) = picked else { return Ok(None) };
        let now = now_iso();
        tx.execute("UPDATE jobs SET state='running', updated_at=?1, acked_at=NULL WHERE id=?2 AND state='queued'", params![now, job.id])
            .map_err(e)?;
        tx.commit().map_err(e)?;
        job.state = JobState::Running;
        job.updated_at = now;
        job.acked_at = None;
        Ok(Some(job))
    }

    /// Accepte et réclame une révision précise du plan dans la même transaction.
    pub fn claim_for_apply(&self, id: &str, expected_plan: &[u8], edited: Option<&WritePlan>) -> VkResult<Job> {
        let edited = edited.map(serde_json::to_vec).transpose().map_err(|x| VkError::Other(x.to_string()))?;
        let mut c = self.c();
        let tx = c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(e)?;
        let mut job = tx
            .query_row("SELECT * FROM jobs WHERE id=?1", [id], row_to_job)
            .optional()
            .map_err(e)?
            .ok_or_else(|| VkError::Other("job inconnu".into()))?;
        if job.state != JobState::NeedsReview {
            return Err(VkError::Other(format!("job {id} n'est pas en revue ({})", job.state.as_str())));
        }
        let actual: Option<Vec<u8>> =
            tx.query_row("SELECT value FROM artifacts WHERE job_id=?1 AND key='plan'", [id], |r| r.get(0)).optional().map_err(e)?;
        if actual.as_deref() != Some(expected_plan) {
            return Err(VkError::Conflict(format!("le plan du job {id} a changé")));
        }
        if let Some(bytes) = edited {
            tx.execute("UPDATE artifacts SET value=?2 WHERE job_id=?1 AND key='plan'", params![id, bytes]).map_err(e)?;
        }
        tx.execute("INSERT OR REPLACE INTO artifacts(job_id,key,value) VALUES(?1,'approved',?2)", params![id, b"true".as_slice()])
            .map_err(e)?;
        let now = now_iso();
        tx.execute(
            "UPDATE jobs SET state='running', stage='apply', updated_at=?1, acked_at=NULL WHERE id=?2 AND state='needs_review'",
            params![now, id],
        )
        .map_err(e)?;
        tx.commit().map_err(e)?;
        job.state = JobState::Running;
        job.stage = Stage::Apply;
        job.updated_at = now;
        job.acked_at = None;
        Ok(job)
    }

    pub fn reject_review(&self, id: &str) -> VkResult<Job> {
        self.c()
            .query_row(
                "UPDATE jobs SET state='cancelled', last_error='rejeté en revue', acked_at=NULL, updated_at=?2
                 WHERE id=?1 AND state='needs_review' RETURNING *",
                params![id, now_iso()],
                row_to_job,
            )
            .optional()
            .map_err(e)?
            .ok_or_else(|| VkError::Other(format!("job {id} n'est plus en revue")))
    }

    /// Met à jour la priorité sans réécrire une étape ou un état potentiellement obsolète.
    pub fn set_priority(&self, id: &str, priority: i32) -> VkResult<Job> {
        self.c()
            .query_row("UPDATE jobs SET priority=?2, updated_at=?3 WHERE id=?1 RETURNING *", params![id, priority, now_iso()], row_to_job)
            .optional()
            .map_err(e)?
            .ok_or_else(|| VkError::Other("job inconnu".into()))
    }

    /// Jobs d'un état donné (sans limite), du plus ancien au plus récent.
    pub fn list_all_in_state(&self, state: JobState) -> VkResult<Vec<Job>> {
        let c = self.c();
        let mut st = c.prepare("SELECT * FROM jobs WHERE state=?1 ORDER BY created_at ASC").map_err(e)?;
        let rows = st.query_map([state.as_str()], row_to_job).map_err(e)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(e)
    }

    pub fn update(&self, job: &Job) -> VkResult<Job> {
        let mut j = job.clone();
        j.updated_at = now_iso();
        self.c()
            .execute(
                "UPDATE jobs SET state=?2, stage=?3, attempts=?4, priority=?5, est_tokens=?6, vault=?7, last_error=?8, updated_at=?9, pipeline=?10, acked_at=CASE WHEN ?2 = 'failed' THEN acked_at ELSE NULL END WHERE id=?1",
                params![j.id, j.state.as_str(), j.stage.as_str(), j.attempts, j.priority, j.est_tokens as i64, j.vault, j.last_error, j.updated_at, j.pipeline],
            )
            .map_err(e)?;
        Ok(j)
    }

    /// Comme [`Queue::update`] mais ne touche pas un job `cancelled` (annulé / purgé
    /// pendant qu'il tournait) : le pipeline ne peut pas écraser une annulation.
    /// `None` si le job est annulé (ou inconnu).
    pub fn update_unless_cancelled(&self, job: &Job) -> VkResult<Option<Job>> {
        self.c()
            .query_row(
                "UPDATE jobs SET state=?2, stage=?3, attempts=?4, est_tokens=?5, vault=?6, last_error=?7, updated_at=?8, pipeline=?9,
                 acked_at=CASE WHEN ?2='failed' THEN acked_at ELSE NULL END WHERE id=?1 AND state != 'cancelled' RETURNING *",
                params![
                    job.id,
                    job.state.as_str(),
                    job.stage.as_str(),
                    job.attempts,
                    job.est_tokens as i64,
                    job.vault,
                    job.last_error,
                    now_iso(),
                    job.pipeline
                ],
                row_to_job,
            )
            .optional()
            .map_err(e)
    }

    /// Relance le job et restaure son brut dans la même transaction.
    /// Si la source manque, conserve l'état et enregistre le motif.
    pub fn update_retry(&self, before: &Job, raw: Option<&[u8]>, error: Option<&str>) -> VkResult<Option<Job>> {
        let mut c = self.c();
        let tx = c.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate).map_err(e)?;
        let (state, attempts) = if error.is_some() { (before.state, before.attempts) } else { (JobState::Queued, 0) };
        let changed = tx
            .execute(
                "UPDATE jobs SET state=?2, attempts=?3, last_error=?4, updated_at=?5,
                 acked_at=CASE WHEN ?2 = 'failed' THEN acked_at ELSE NULL END
                 WHERE id=?1 AND state=?6 AND stage=?7 AND attempts=?8 AND last_error IS ?9
                 AND NOT EXISTS (SELECT 1 FROM purges WHERE job_id=?1)",
                params![
                    before.id,
                    state.as_str(),
                    attempts,
                    error,
                    now_iso(),
                    before.state.as_str(),
                    before.stage.as_str(),
                    before.attempts,
                    before.last_error
                ],
            )
            .map_err(e)?;
        if changed == 0 {
            return Ok(None);
        }
        if let Some(bytes) = raw {
            tx.execute("INSERT OR IGNORE INTO artifacts(job_id,key,value) VALUES(?1,'raw',?2)", params![before.id, bytes]).map_err(e)?;
        }
        let job = tx.query_row("SELECT * FROM jobs WHERE id=?1", [&before.id], row_to_job).map_err(e)?;
        tx.commit().map_err(e)?;
        Ok(Some(job))
    }

    /// Supprime tous les artefacts d'un job (contenu brut, converti, prompt, plan…).
    pub fn delete_artifacts(&self, job: &str) -> VkResult<usize> {
        self.c().execute("DELETE FROM artifacts WHERE job_id=?1", [job]).map_err(e)
    }

    /// Supprime uniquement les gros artefacts transitoires (`raw`, `doc`, `redacted`) d'un job
    /// terminal tout en conservant les métadonnées utiles (`plan`, `applied`, `archive`, `usage`, `prompt`).
    pub fn delete_transient_artifacts(&self, job: &str) -> VkResult<usize> {
        self.c().execute("DELETE FROM artifacts WHERE job_id=?1 AND key IN ('raw','doc','redacted')", [job]).map_err(e)
    }

    /// Libère quelques pages libres de la base interne sans bloquer longuement.
    pub fn incremental_vacuum(&self, pages: usize) -> VkResult<()> {
        self.c().execute_batch(&format!("PRAGMA incremental_vacuum({pages});")).map_err(e)
    }

    /// Trace d'une purge — jamais de contenu du document, seulement des compteurs.
    pub fn record_purge(&self, job: &str, vault: Option<&str>, reverted: usize, kept: usize, archive_removed: bool) -> VkResult<()> {
        self.c()
            .execute(
                "INSERT INTO purges(at,job_id,vault,reverted,kept,archive_removed) VALUES(?1,?2,?3,?4,?5,?6)",
                params![now_iso(), job, vault, reverted as i64, kept as i64, archive_removed as i64],
            )
            .map_err(e)?;
        Ok(())
    }

    /// Supprime le journal d'annulation d'un job (il contient du contenu de notes).
    pub fn delete_undo_for_job(&self, job: &str) -> VkResult<usize> {
        self.c().execute("DELETE FROM undo WHERE job_id=?1", [job]).map_err(e)
    }

    /// Un autre job non annulé partage-t-il ce contenu (donc la même archive brute) ?
    pub fn other_live_job_with_sha(&self, sha: &str, vault: Option<&str>, exclude: &str) -> VkResult<bool> {
        self.c()
            .query_row(
                "SELECT COUNT(*) FROM jobs WHERE sha256=?1 AND id != ?2 AND state != 'cancelled' AND vault IS ?3",
                params![sha, exclude, vault],
                |r| r.get::<_, i64>(0),
            )
            .map(|n| n > 0)
            .map_err(e)
    }

    /// Nombre de purges enregistrées pour un job.
    pub fn purge_count(&self, job: &str) -> VkResult<u64> {
        self.c().query_row("SELECT COUNT(*) FROM purges WHERE job_id=?1", [job], |r| r.get::<_, i64>(0)).map(|n| n as u64).map_err(e)
    }

    pub fn set_state(&self, id: &str, state: JobState, err: Option<&str>) -> VkResult<Option<Job>> {
        self.c()
            .query_row(
                "UPDATE jobs SET state=?2, last_error=?3, updated_at=?4,
                 acked_at=CASE WHEN ?2='failed' THEN acked_at ELSE NULL END WHERE id=?1 RETURNING *",
                params![id, state.as_str(), err, now_iso()],
                row_to_job,
            )
            .optional()
            .map_err(e)
    }

    /// Reprise après crash : un job resté `running` repart en `queued`
    /// (ses étapes déjà faites sont dans `artifacts`).
    pub fn recover(&self) -> VkResult<usize> {
        self.c().execute("UPDATE jobs SET state='queued' WHERE state='running'", []).map_err(e)
    }

    pub fn counts(&self) -> VkResult<BTreeMap<String, u64>> {
        let c = self.c();
        let mut st = c.prepare("SELECT state, COUNT(*) FROM jobs GROUP BY state").map_err(e)?;
        let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as u64))).map_err(e)?;
        rows.collect::<Result<BTreeMap<_, _>, _>>().map_err(e)
    }

    /// Somme des estimations de tokens des jobs en attente (« 12 jobs ≈ 48 k tokens »).
    pub fn pending_estimate(&self) -> VkResult<(u64, u64)> {
        self.c()
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(est_tokens),0) FROM jobs WHERE state IN ('queued','paused','waiting_budget')",
                [],
                |r| Ok((r.get::<_, i64>(0)? as u64, r.get::<_, i64>(1)? as u64)),
            )
            .map_err(e)
    }

    // ------------------------------------------------------------ artefacts

    pub fn put_artifact(&self, job: &str, key: &str, value: &[u8]) -> VkResult<()> {
        self.c().execute("INSERT OR REPLACE INTO artifacts(job_id,key,value) VALUES(?1,?2,?3)", params![job, key, value]).map_err(e)?;
        Ok(())
    }

    pub fn has_artifact(&self, job: &str, key: &str) -> VkResult<bool> {
        self.c()
            .query_row("SELECT EXISTS(SELECT 1 FROM artifacts WHERE job_id=?1 AND key=?2)", params![job, key], |row| row.get(0))
            .map_err(e)
    }

    pub fn get_artifact(&self, job: &str, key: &str) -> VkResult<Option<Vec<u8>>> {
        self.c().query_row("SELECT value FROM artifacts WHERE job_id=?1 AND key=?2", params![job, key], |r| r.get(0)).optional().map_err(e)
    }

    pub fn put_json<T: serde::Serialize>(&self, job: &str, key: &str, v: &T) -> VkResult<()> {
        self.put_artifact(job, key, &serde_json::to_vec(v).map_err(|x| VkError::Other(x.to_string()))?)
    }

    pub fn get_json<T: serde::de::DeserializeOwned>(&self, job: &str, key: &str) -> VkResult<Option<T>> {
        match self.get_artifact(job, key)? {
            Some(b) => serde_json::from_slice(&b).map(Some).map_err(|x| VkError::Other(x.to_string())),
            None => Ok(None),
        }
    }

    pub fn begin_vault_write<T: serde::Serialize>(&self, job: &str, intent: &T) -> VkResult<()> {
        let bytes = serde_json::to_vec(intent).map_err(|x| VkError::Other(x.to_string()))?;
        self.durable(|c| {
            c.execute("INSERT INTO artifacts(job_id,key,value) VALUES(?1,'write_intent',?2)", params![job, bytes]).map_err(e)?;
            Ok(())
        })
    }

    pub fn pending_write_jobs(&self) -> VkResult<Vec<String>> {
        let c = self.c();
        let mut st = c.prepare("SELECT job_id FROM artifacts WHERE key='write_intent' ORDER BY job_id").map_err(e)?;
        let rows = st.query_map([], |r| r.get(0)).map_err(e)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(e)
    }

    pub fn discard_write_intent(&self, job: &str) -> VkResult<()> {
        self.durable(|c| {
            c.execute("DELETE FROM artifacts WHERE job_id=?1 AND key='write_intent'", [job]).map_err(e)?;
            Ok(())
        })
    }

    /// Rend le journal d'annulation et le point de reprise visibles ensemble.
    pub fn commit_vault_write<T: serde::Serialize>(
        &self,
        job: &str,
        vault: &str,
        checkpoint: &str,
        written: &[String],
        undo: &[T],
    ) -> VkResult<()> {
        let bytes = serde_json::to_vec(written).map_err(|x| VkError::Other(x.to_string()))?;
        self.durable(|c| {
            let tx = c.transaction().map_err(e)?;
            let now = now_iso();
            for entry in undo {
                tx.execute(
                    "INSERT INTO undo(job_id,vault,entry,applied_at) VALUES(?1,?2,?3,?4)",
                    params![job, vault, serde_json::to_string(entry).map_err(|x| VkError::Other(x.to_string()))?, now],
                )
                .map_err(e)?;
            }
            tx.execute("INSERT INTO artifacts(job_id,key,value) VALUES(?1,?2,?3)", params![job, checkpoint, bytes]).map_err(e)?;
            tx.execute("DELETE FROM artifacts WHERE job_id=?1 AND key='write_intent'", [job]).map_err(e)?;
            tx.commit().map_err(e)
        })
    }

    // ------------------------------------------------------------ pauses

    pub fn set_pause(&self, scope: &PauseScope, paused: bool) -> VkResult<()> {
        self.c()
            .execute(
                "INSERT OR REPLACE INTO pauses(scope,paused,updated_at) VALUES(?1,?2,?3)",
                params![scope.key(), paused as i64, now_iso()],
            )
            .map_err(e)?;
        Ok(())
    }

    pub fn paused_scopes(&self) -> VkResult<Vec<PauseScope>> {
        let c = self.c();
        let mut st = c.prepare("SELECT scope FROM pauses WHERE paused=1").map_err(e)?;
        let rows = st.query_map([], |r| r.get::<_, String>(0)).map_err(e)?;
        Ok(rows.filter_map(|r| r.ok()).filter_map(|k| PauseScope::from_key(&k)).collect())
    }

    pub fn is_paused(&self, scope: &PauseScope) -> VkResult<bool> {
        Ok(self.paused_scopes()?.contains(scope))
    }

    // ------------------------------------------------------------ usage

    pub fn record_usage(&self, u: &Usage) -> VkResult<()> {
        budget::insert_usage(&self.c(), u)
    }

    /// Totaux d'un fournisseur depuis un préfixe de date ISO (`2026-11-20` = jour, `2026-11` = mois).
    pub fn usage_since(&self, provider: &str, prefix: &str) -> VkResult<UsageTotals> {
        self.c()
            .query_row(
                "SELECT COALESCE(SUM(input_tokens+output_tokens),0), COALESCE(SUM(cost),0), COUNT(*) FROM usage WHERE provider=?1 AND substr(at,1,?3)=?2",
                params![provider, prefix, prefix.len() as i64],
                |r| Ok(UsageTotals { tokens: r.get::<_, i64>(0)? as u64, cost: r.get(1)?, calls: r.get::<_, i64>(2)? as u64 }),
            )
            .map_err(e)
    }

    /// Agrège les totaux de tous les fournisseurs en une seule requête SQL (`GROUP BY provider`).
    pub fn usage_by_provider_since(&self, prefix: &str) -> VkResult<BTreeMap<String, UsageTotals>> {
        let c = self.c();
        let mut st = c
            .prepare(
                "SELECT provider, COALESCE(SUM(input_tokens+output_tokens),0), COALESCE(SUM(cost),0), COUNT(*) \
                 FROM usage WHERE substr(at,1,?2)=?1 GROUP BY provider",
            )
            .map_err(e)?;
        let rows = st
            .query_map(params![prefix, prefix.len() as i64], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    UsageTotals { tokens: r.get::<_, i64>(1)? as u64, cost: r.get(2)?, calls: r.get::<_, i64>(3)? as u64 },
                ))
            })
            .map_err(e)?;
        rows.collect::<Result<BTreeMap<_, _>, _>>().map_err(e)
    }

    pub fn recent_usage(&self, limit: usize) -> VkResult<Vec<Usage>> {
        let c = self.c();
        let mut st = c
            .prepare("SELECT provider,model,input_tokens,output_tokens,cached_tokens,cost,measured,job_id,at,latency_ms FROM usage ORDER BY id DESC LIMIT ?1")
            .map_err(e)?;
        let rows = st
            .query_map([limit as i64], |r| {
                Ok(Usage {
                    provider: r.get(0)?,
                    model: r.get(1)?,
                    input_tokens: r.get::<_, i64>(2)? as u64,
                    output_tokens: r.get::<_, i64>(3)? as u64,
                    cached_tokens: r.get::<_, i64>(4)? as u64,
                    cost_estimate: r.get(5)?,
                    measured: r.get::<_, i64>(6)? != 0,
                    job_id: r.get(7)?,
                    at: r.get(8)?,
                    latency_ms: r.get::<_, i64>(9)? as u64,
                })
            })
            .map_err(e)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(e)
    }

    // ------------------------------------------------------------ undo

    pub fn record_undo<T: serde::Serialize>(&self, job: &str, vault: &str, entries: &[T]) -> VkResult<()> {
        let mut c = self.c();
        let tx = c.transaction().map_err(e)?;
        let now = now_iso();
        for en in entries {
            tx.execute(
                "INSERT INTO undo(job_id,vault,entry,applied_at) VALUES(?1,?2,?3,?4)",
                params![job, vault, serde_json::to_string(en).map_err(|x| VkError::Other(x.to_string()))?, now],
            )
            .map_err(e)?;
        }
        tx.commit().map_err(e)?;
        Ok(())
    }

    /// Entrées non annulées d'un job, plus récentes d'abord : (id, coffre, json).
    pub fn undo_for_job(&self, job: &str) -> VkResult<Vec<(i64, String, String)>> {
        self.undo_query("SELECT id,vault,entry FROM undo WHERE job_id=?1 AND reverted=0 ORDER BY id DESC", job)
    }

    /// Toutes les entrées d'un job (annulées incluses), ordre d'écriture : (id, coffre, json, annulée).
    pub fn undo_all_for_job(&self, job: &str) -> VkResult<Vec<(i64, String, String, bool)>> {
        let c = self.c();
        let mut st = c.prepare("SELECT id,vault,entry,reverted FROM undo WHERE job_id=?1 ORDER BY id ASC").map_err(e)?;
        let rows = st.query_map([job], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, i64>(3)? != 0))).map_err(e)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(e)
    }

    /// Jobs dont l'état est dans `states`, plus récents d'abord.
    pub fn list_states(&self, states: &[JobState], limit: usize) -> VkResult<Vec<Job>> {
        let c = self.c();
        if states.is_empty() {
            return Ok(vec![]);
        }
        let marks = (1..=states.len()).map(|i| format!("?{i}")).collect::<Vec<_>>().join(",");
        let sql = format!("SELECT * FROM jobs WHERE state IN ({marks}) ORDER BY updated_at DESC LIMIT {}", limit.min(10_000));
        let mut st = c.prepare(&sql).map_err(e)?;
        let rows = st.query_map(rusqlite::params_from_iter(states.iter().map(|s| s.as_str())), row_to_job).map_err(e)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(e)
    }

    /// Entrées non annulées appliquées depuis un horodatage ISO.
    pub fn undo_since(&self, since_iso: &str) -> VkResult<Vec<(i64, String, String)>> {
        self.undo_query("SELECT id,vault,entry FROM undo WHERE applied_at>=?1 AND reverted=0 ORDER BY id DESC", since_iso)
    }

    fn undo_query(&self, sql: &str, arg: &str) -> VkResult<Vec<(i64, String, String)>> {
        let c = self.c();
        let mut st = c.prepare(sql).map_err(e)?;
        let rows = st.query_map([arg], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map_err(e)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(e)
    }

    pub fn mark_reverted(&self, undo_id: i64) -> VkResult<()> {
        self.c().execute("UPDATE undo SET reverted=1 WHERE id=?1", [undo_id]).map_err(e)?;
        Ok(())
    }

    // ------------------------------------------------------------ audit

    pub fn record_egress(&self, r: &EgressRecord) -> VkResult<()> {
        self.c()
            .execute(
                "INSERT INTO audit(at,provider,host,bytes_out,bytes_in,tokens,payload_sha256,allowed,reason) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
                params![r.at, r.provider, r.host, r.bytes_out as i64, r.bytes_in as i64, r.tokens as i64, r.payload_sha256, r.allowed as i64, r.reason],
            )
            .map_err(e)?;
        Ok(())
    }

    pub fn list_egress(&self, limit: usize) -> VkResult<Vec<EgressRecord>> {
        let c = self.c();
        let mut st = c
            .prepare("SELECT at,provider,host,bytes_out,bytes_in,tokens,payload_sha256,allowed,reason FROM audit ORDER BY id DESC LIMIT ?1")
            .map_err(e)?;
        let rows = st
            .query_map([limit as i64], |r| {
                Ok(EgressRecord {
                    at: r.get(0)?,
                    provider: r.get(1)?,
                    host: r.get(2)?,
                    bytes_out: r.get::<_, i64>(3)? as u64,
                    bytes_in: r.get::<_, i64>(4)? as u64,
                    tokens: r.get::<_, i64>(5)? as u64,
                    payload_sha256: r.get(6)?,
                    allowed: r.get::<_, i64>(7)? != 0,
                    reason: r.get(8)?,
                })
            })
            .map_err(e)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(e)
    }
}

fn row_to_job(r: &rusqlite::Row<'_>) -> rusqlite::Result<Job> {
    let kind: String = r.get("kind")?;
    let source: String = r.get("source")?;
    let state: String = r.get("state")?;
    let stage: String = r.get("stage")?;
    let conv = |m: String| rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, m.into());
    Ok(Job {
        id: r.get("id")?,
        kind: serde_json::from_str(&kind).map_err(|x| conv(x.to_string()))?,
        source: serde_json::from_str(&source).map_err(|x| conv(x.to_string()))?,
        state: JobState::parse(&state).ok_or_else(|| conv(state.clone()))?,
        stage: Stage::parse(&stage).ok_or_else(|| conv(stage.clone()))?,
        attempts: r.get::<_, i64>("attempts")? as u32,
        priority: r.get::<_, i64>("priority")? as i32,
        est_tokens: r.get::<_, i64>("est_tokens")? as u64,
        vault: r.get("vault")?,
        pipeline: r.get("pipeline")?,
        last_error: r.get("last_error")?,
        created_at: r.get("created_at")?,
        updated_at: r.get("updated_at")?,
        acked_at: r.get("acked_at")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn src(sha: &str) -> SourceRef {
        SourceRef { origin: SourceKind::Drop, path: Some("/x/a.md".into()), name: "a.md".into(), sha256: sha.into() }
    }

    #[test]
    fn enqueue_dedup_and_order() {
        let q = Queue::open_in_memory().unwrap();
        let (a, new_a) = q.enqueue(JobKind::Ingest, src("aa"), "p", Some("main"), 0, 10).unwrap();
        let (a2, new_a2) = q.enqueue(JobKind::Ingest, src("aa"), "p", Some("main"), 0, 10).unwrap();
        assert!(new_a && !new_a2);
        assert_eq!(a.id, a2.id);
        let (b, _) = q.enqueue(JobKind::Ingest, src("bb"), "p", Some("main"), 5, 20).unwrap();
        assert_eq!(q.next_runnable(&[]).unwrap().unwrap().id, b.id, "priorité d'abord");
        assert_eq!(q.next_runnable(std::slice::from_ref(&b.id)).unwrap().unwrap().id, a.id);
        assert_eq!(q.pending_estimate().unwrap(), (2, 30));
    }

    #[test]
    fn dedup_keeps_failed_and_skipped_but_not_cancelled() {
        let q = Queue::open_in_memory().unwrap();
        for (sha, st, again) in [("f1", JobState::Failed, false), ("s1", JobState::Skipped, false), ("c1", JobState::Cancelled, true)] {
            let (a, _) = q.enqueue(JobKind::Ingest, src(sha), "p", Some("main"), 0, 1).unwrap();
            q.set_state(&a.id, st, Some("x")).unwrap();
            let (b, created) = q.enqueue(JobKind::Ingest, src(sha), "p", Some("main"), 0, 1).unwrap();
            assert_eq!(created, again, "{sha}");
            assert_eq!(b.id == a.id, !again, "{sha}");
        }
    }

    #[test]
    fn free_runnable_ignores_recency_window() {
        let q = Queue::open_in_memory().unwrap();
        let (old, _) = q.enqueue(JobKind::Ingest, src("old"), "p", None, 0, 1).unwrap();
        for i in 0..300 {
            let (j, _) = q.enqueue(JobKind::Ingest, src(&format!("n{i}")), "p", None, 0, 1).unwrap();
            let mut j = j;
            j.stage = Stage::Classify;
            q.update(&j).unwrap();
        }
        assert_eq!(q.next_free_runnable().unwrap().unwrap().id, old.id);
    }

    #[test]
    fn dedup_released_after_cancel() {
        let q = Queue::open_in_memory().unwrap();
        let (a, _) = q.enqueue(JobKind::Ingest, src("cc"), "p", None, 0, 1).unwrap();
        q.set_state(&a.id, JobState::Cancelled, None).unwrap();
        let (_, created) = q.enqueue(JobKind::Ingest, src("cc"), "p", None, 0, 1).unwrap();
        assert!(created);
    }

    #[test]
    fn recover_running_jobs() {
        let q = Queue::open_in_memory().unwrap();
        let (a, _) = q.enqueue(JobKind::Ingest, src("dd"), "p", None, 0, 1).unwrap();
        q.set_state(&a.id, JobState::Running, None).unwrap();
        assert_eq!(q.recover().unwrap(), 1);
        assert_eq!(q.get(&a.id).unwrap().unwrap().state, JobState::Queued);
    }

    #[test]
    fn artifacts_and_pauses_persist() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("db/vk.sqlite");
        {
            let q = Queue::open(&p).unwrap();
            let (a, _) = q.enqueue(JobKind::Ingest, src("ee"), "p", None, 0, 1).unwrap();
            q.put_json(&a.id, "text", &"bonjour").unwrap();
            q.set_pause(&PauseScope::Provider("anthropic".into()), true).unwrap();
            q.set_pause(&PauseScope::Global, true).unwrap();
            q.set_pause(&PauseScope::Global, false).unwrap();
        }
        let q = Queue::open(&p).unwrap();
        let j = q.list(None, 10).unwrap().pop().unwrap();
        assert_eq!(q.get_json::<String>(&j.id, "text").unwrap().unwrap(), "bonjour");
        assert_eq!(q.paused_scopes().unwrap(), vec![PauseScope::Provider("anthropic".into())]);
    }

    #[test]
    fn usage_totals_by_prefix() {
        let q = Queue::open_in_memory().unwrap();
        for (at, t) in [("2026-11-20T10:00:00+0100", 100), ("2026-11-19T10:00:00+0100", 50), ("2026-10-01T10:00:00+0100", 7)] {
            q.record_usage(&Usage {
                provider: "p".into(),
                model: "m".into(),
                input_tokens: t,
                output_tokens: 0,
                cached_tokens: 0,
                cost_estimate: 0.5,
                measured: true,
                job_id: None,
                at: at.into(),
                latency_ms: 1,
            })
            .unwrap();
        }
        assert_eq!(q.usage_since("p", "2026-11-20").unwrap().tokens, 100);
        let m = q.usage_since("p", "2026-11").unwrap();
        assert_eq!((m.tokens, m.calls), (150, 2));
        assert_eq!(q.usage_since("autre", "2026").unwrap().calls, 0);
    }

    #[test]
    fn undo_journal() {
        let q = Queue::open_in_memory().unwrap();
        q.record_undo("j1", "main", &["e1", "e2"]).unwrap();
        let u = q.undo_for_job("j1").unwrap();
        assert_eq!(u.len(), 2);
        assert_eq!(u[0].2, "\"e2\"", "plus récent d'abord");
        q.mark_reverted(u[0].0).unwrap();
        assert_eq!(q.undo_for_job("j1").unwrap().len(), 1);
        assert_eq!(q.undo_since("2000").unwrap().len(), 1);
    }

    #[test]
    fn audit_never_stores_payload() {
        let q = Queue::open_in_memory().unwrap();
        q.record_egress(&EgressRecord {
            at: now_iso(),
            provider: "p".into(),
            host: "api.example.com".into(),
            bytes_out: 10,
            bytes_in: 20,
            tokens: 5,
            payload_sha256: "abc".into(),
            allowed: true,
            reason: "ok".into(),
        })
        .unwrap();
        let r = q.list_egress(5).unwrap();
        assert_eq!(r[0].host, "api.example.com");
    }

    #[test]
    fn sql_injection_in_ids_is_inert() {
        let q = Queue::open_in_memory().unwrap();
        assert!(q.get("x' OR '1'='1").unwrap().is_none());
        q.put_artifact("nope'; DROP TABLE jobs;--", "k", b"v").unwrap_err();
        assert!(q.list(None, 1).is_ok());
    }

    fn failed_job(q: &Queue, sha: &str) -> Job {
        let (mut j, _) = q.enqueue(JobKind::Ingest, src(sha), "default", None, 0, 0).unwrap();
        j.state = JobState::Failed;
        j.last_error = Some("boom".into());
        q.update(&j).unwrap()
    }

    #[test]
    fn migration_v1_to_v2_is_idempotent() {
        let dir = std::env::temp_dir().join(format!("vkq-mig-{}", new_id("mig")));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("q.db");
        {
            let c = Connection::open(&path).unwrap();
            c.execute_batch(
                "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                 CREATE TABLE jobs (id TEXT PRIMARY KEY, kind TEXT NOT NULL, source TEXT NOT NULL, sha256 TEXT NOT NULL,
                  state TEXT NOT NULL, stage TEXT NOT NULL, attempts INTEGER NOT NULL DEFAULT 0, priority INTEGER NOT NULL DEFAULT 0,
                  est_tokens INTEGER NOT NULL DEFAULT 0, vault TEXT, pipeline TEXT NOT NULL, last_error TEXT,
                  created_at TEXT NOT NULL, updated_at TEXT NOT NULL);
                 INSERT INTO meta VALUES('schema','1');",
            )
            .unwrap();
        }
        for _ in 0..2 {
            let q = Queue::open(&path).unwrap();
            let c = q.c();
            let n: i64 = c.query_row("SELECT COUNT(*) FROM pragma_table_info('jobs') WHERE name='acked_at'", [], |r| r.get(0)).unwrap();
            assert_eq!(n, 1);
            let v: String = c.query_row("SELECT value FROM meta WHERE key='schema'", [], |r| r.get(0)).unwrap();
            assert_eq!(v, "2");
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn ack_unack_and_only_failed() {
        let q = Queue::open_in_memory().unwrap();
        let f = failed_job(&q, "a");
        let (queued, _) = q.enqueue(JobKind::Ingest, src("b"), "default", None, 0, 0).unwrap();
        assert_eq!(q.ack(&[f.id.clone(), queued.id.clone()], true).unwrap(), 1);
        assert!(q.get(&f.id).unwrap().unwrap().acked_at.is_some());
        assert!(q.get(&queued.id).unwrap().unwrap().acked_at.is_none());
        assert_eq!(q.ack(std::slice::from_ref(&f.id), false).unwrap(), 1);
        assert!(q.get(&f.id).unwrap().unwrap().acked_at.is_none());
    }

    #[test]
    fn ack_many_ids_in_chunks() {
        let q = Queue::open_in_memory().unwrap();
        let ids: Vec<JobId> = (0..1100).map(|i| failed_job(&q, &format!("s{i}")).id).collect();
        assert_eq!(q.ack(&ids, true).unwrap(), 1100);
        assert_eq!(q.failure_counts(None).unwrap(), (0, 0));
    }

    #[test]
    fn update_resets_ack_when_leaving_failed() {
        let q = Queue::open_in_memory().unwrap();
        let mut f = failed_job(&q, "a");
        q.ack(std::slice::from_ref(&f.id), true).unwrap();
        q.update(&f).unwrap();
        assert!(q.get(&f.id).unwrap().unwrap().acked_at.is_some(), "reste failed : conservé");
        f.state = JobState::Queued;
        q.update(&f).unwrap();
        assert!(q.get(&f.id).unwrap().unwrap().acked_at.is_none());
        f.state = JobState::Failed;
        q.update(&f).unwrap();
        q.ack(std::slice::from_ref(&f.id), true).unwrap();
        f.state = JobState::Queued;
        q.update_unless_cancelled(&f).unwrap();
        assert!(q.get(&f.id).unwrap().unwrap().acked_at.is_none());
    }

    #[test]
    fn counts_with_horizon_and_open_list() {
        let q = Queue::open_in_memory().unwrap();
        let a = failed_job(&q, "a");
        let b = failed_job(&q, "b");
        let c = failed_job(&q, "c");
        q.ack(std::slice::from_ref(&c.id), true).unwrap();
        assert_eq!(q.failure_counts(None).unwrap(), (2, 2));
        assert_eq!(q.failure_counts(Some("9999-01-01T00:00:00Z")).unwrap(), (2, 0));
        assert_eq!(q.failure_counts(Some("0000-01-01T00:00:00Z")).unwrap(), (2, 2));
        let open = q.list_open_failures(10).unwrap();
        let ids: Vec<_> = open.iter().map(|j| j.id.clone()).collect();
        assert!(ids.contains(&a.id) && ids.contains(&b.id) && !ids.contains(&c.id));
        assert_eq!(q.list_open_failures(1).unwrap().len(), 1);
        assert_eq!(q.notif_seen_at().unwrap(), None);
        q.set_notif_seen_at("2026-01-01T00:00:00Z").unwrap();
        assert_eq!(q.notif_seen_at().unwrap().as_deref(), Some("2026-01-01T00:00:00Z"));
    }

    #[test]
    fn claim_is_atomic_and_excludes_more_than_fifty_without_starvation() {
        let q = Queue::open_in_memory().unwrap();
        let mut excluded = vec![];
        for i in 0..65 {
            let (j, _) = q.enqueue(JobKind::Ingest, src(&format!("ex{i}")), "p", Some("main"), 10, 1).unwrap();
            excluded.push(j.id);
        }
        let (target, _) = q.enqueue(JobKind::Ingest, src("target"), "p", Some("main"), 0, 1).unwrap();
        let claimed = q.claim_next_runnable(&excluded).unwrap().expect("pas de famine au-delà de 50 jobs");
        assert_eq!(claimed.id, target.id);
        assert_eq!(claimed.state, JobState::Running);
        assert_eq!(q.get(&target.id).unwrap().unwrap().state, JobState::Running);
        assert!(q.claim_next_runnable(&excluded).unwrap().is_none(), "déjà réclamé");
    }

    #[test]
    fn mirror_dedup_distinguishes_paths_and_commits_initial_artifacts() {
        let q = Queue::open_in_memory().unwrap();
        let mut s1 = src("same_sha");
        s1.path = Some("/cours/CH1/intro.md".into());
        let (j1, c1) = q
            .enqueue_with_artifacts(
                JobKind::Ingest,
                s1.clone(),
                "p",
                Some("main"),
                0,
                1,
                Stage::Detect,
                JobState::Queued,
                s1.path.as_deref(),
                &[("raw", b"bonjour")],
            )
            .unwrap();
        assert!(c1);
        assert_eq!(q.get_artifact(&j1.id, "raw").unwrap().unwrap(), b"bonjour");

        // Même chemin miroir + même sha → dédupliqué
        let (_, c_dup) = q
            .enqueue_with_artifacts(
                JobKind::Ingest,
                s1,
                "p",
                Some("main"),
                0,
                1,
                Stage::Detect,
                JobState::Queued,
                Some("/cours/CH1/intro.md"),
                &[("raw", b"bonjour")],
            )
            .unwrap();
        assert!(!c_dup);

        // Chemin miroir déplacé vers CH2 + même sha → nouveau job créé !
        let mut s2 = src("same_sha");
        s2.path = Some("/cours/CH2/intro.md".into());
        let (j2, c2) = q
            .enqueue_with_artifacts(
                JobKind::Ingest,
                s2,
                "p",
                Some("main"),
                0,
                1,
                Stage::Detect,
                JobState::Queued,
                Some("/cours/CH2/intro.md"),
                &[("raw", b"bonjour")],
            )
            .unwrap();
        assert!(c2 && j2.id != j1.id);
    }
}
