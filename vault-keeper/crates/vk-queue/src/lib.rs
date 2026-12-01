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

use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::Mutex;
use vk_types::*;

const CONNECTION_PRAGMAS: &str = r#"
PRAGMA journal_mode = WAL;
-- WAL + NORMAL : pas de corruption possible ; au pire les dernières transactions sont perdues
-- sur coupure de courant (jobs idempotents, reprise). FULL = un fsync par écriture (banc F4).
PRAGMA synchronous = NORMAL;
PRAGMA foreign_keys = ON;
"#;

const SCHEMA_DDL: &str = r#"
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
  acked_at TEXT,
  crash_recoveries INTEGER NOT NULL DEFAULT 0,
  crash_stage TEXT,
  run_id INTEGER NOT NULL DEFAULT 0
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
  cost REAL NOT NULL, measured INTEGER NOT NULL, job_id TEXT, at TEXT NOT NULL, latency_ms INTEGER NOT NULL,
  cloud INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS usage_at ON usage(provider, at);
CREATE TABLE IF NOT EXISTS usage_reservations (
  id TEXT PRIMARY KEY, provider TEXT NOT NULL, cloud INTEGER NOT NULL,
  tokens INTEGER NOT NULL, cost REAL NOT NULL, expires_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS undo (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  job_id TEXT NOT NULL, vault TEXT NOT NULL, entry TEXT NOT NULL,
  applied_at TEXT NOT NULL, reverted INTEGER NOT NULL DEFAULT 0,
  reverting INTEGER NOT NULL DEFAULT 0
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

pub const SCHEMA_VERSION: i64 = 3;

const HIGH_PRIO_STREAK_LIMIT: u32 = 4;

pub struct Queue {
    conn: Mutex<Connection>,
    high_prio_streak: AtomicU32,
}

#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct UsageTotals {
    pub tokens: u64,
    pub cost: f64,
    pub calls: u64,
}

/// Résultat détaillé d'une reprise après crash (`Queue::recover_detailed`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveredJob {
    pub id: String,
    pub stage: Stage,
    pub quarantined: bool,
    pub crash_recoveries: u32,
}

/// Statistiques de stockage de la base interne (`Queue::storage_stats`).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct StorageStats {
    pub page_count: u64,
    pub freelist_count: u64,
    pub page_size: u64,
    pub auto_vacuum: u32,
    pub artifacts_by_key: Vec<(String, u64)>,
    pub artifacts_by_state: Vec<(String, u64)>,
}

/// Empreinte SHA-256 hexadécimale minuscule.
pub fn sha256_hex(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

static ID_COUNTER: AtomicU64 = AtomicU64::new(0);

fn new_id(seed: &str) -> JobId {
    let n = ID_COUNTER.fetch_add(1, Ordering::Relaxed);
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let h = Sha256::digest(format!("{seed}|{nanos}|{n}|{}", std::process::id()));
    hex::encode(&h[..8])
}

fn read_schema_version(conn: &Connection) -> VkResult<(i64, Option<i64>, bool)> {
    let uv: i64 = conn.pragma_query_value(None, "user_version", |r| r.get(0)).map_err(e)?;
    let has_meta: bool =
        conn.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='meta')", [], |r| r.get(0)).map_err(e)?;
    let meta_v = if has_meta {
        let raw: Option<String> = conn.query_row("SELECT value FROM meta WHERE key='schema'", [], |r| r.get(0)).optional().map_err(e)?;
        raw.and_then(|s| s.parse::<i64>().ok())
    } else {
        None
    };
    Ok((uv, meta_v, has_meta))
}

fn has_column(conn: &Connection, table: &str, col: &str) -> VkResult<bool> {
    let mut st = conn.prepare(&format!("PRAGMA table_info({table})")).map_err(e)?;
    let names = st.query_map([], |r| r.get::<_, String>(1)).map_err(e)?;
    for n in names {
        if n.map_err(e)? == col {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Migration transactionnelle (`IMMEDIATE`) et idempotente vers le schéma courant (v3) :
/// ré-examine la version et l'état réel des tables/colonnes sous verrou d'écriture avant
/// d'appliquer v1→v2 puis v2→v3, et synchronise `meta.schema` et `PRAGMA user_version`.
fn migrate(conn: &mut Connection) -> VkResult<()> {
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate).map_err(e)?;
    let (uv, meta_v, has_meta) = read_schema_version(&tx)?;
    let current = meta_v.unwrap_or(0).max(uv);
    if current > SCHEMA_VERSION {
        return Err(VkError::Config(format!("base v{current} plus récente que l'app (v{SCHEMA_VERSION})")));
    }
    if has_meta && uv == SCHEMA_VERSION && meta_v == Some(SCHEMA_VERSION) {
        tx.commit().map_err(e)?;
        return Ok(());
    }

    tx.execute_batch(SCHEMA_DDL).map_err(e)?;
    tx.execute_batch(search::SEARCH_SCHEMA).map_err(e)?;

    // v1 -> v2
    if !has_column(&tx, "jobs", "acked_at")? {
        tx.execute("ALTER TABLE jobs ADD COLUMN acked_at TEXT", []).map_err(e)?;
    }
    tx.execute_batch("CREATE INDEX IF NOT EXISTS jobs_failed_open ON jobs(updated_at DESC) WHERE state='failed' AND acked_at IS NULL;")
        .map_err(e)?;

    // v2 -> v3
    if !has_column(&tx, "jobs", "crash_recoveries")? {
        tx.execute("ALTER TABLE jobs ADD COLUMN crash_recoveries INTEGER NOT NULL DEFAULT 0", []).map_err(e)?;
    }
    if !has_column(&tx, "jobs", "crash_stage")? {
        tx.execute("ALTER TABLE jobs ADD COLUMN crash_stage TEXT", []).map_err(e)?;
    }
    if !has_column(&tx, "jobs", "run_id")? {
        tx.execute("ALTER TABLE jobs ADD COLUMN run_id INTEGER NOT NULL DEFAULT 0", []).map_err(e)?;
    }
    if !has_column(&tx, "usage", "cloud")? {
        tx.execute("ALTER TABLE usage ADD COLUMN cloud INTEGER NOT NULL DEFAULT 0", []).map_err(e)?;
        tx.execute("UPDATE usage SET cloud = 1 WHERE cost > 0", []).map_err(e)?;
    }
    if !has_column(&tx, "undo", "reverting")? {
        tx.execute("ALTER TABLE undo ADD COLUMN reverting INTEGER NOT NULL DEFAULT 0", []).map_err(e)?;
    }
    if !has_column(&tx, "note_embeddings", "origin")? {
        tx.execute("ALTER TABLE note_embeddings ADD COLUMN origin TEXT NOT NULL DEFAULT ''", []).map_err(e)?;
    }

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

        // Vérifier la version AVANT tout PRAGMA d'écriture ou DDL afin de ne jamais
        // altérer une base produite par une version plus récente de l'app.
        let (uv, meta_v, has_meta) = read_schema_version(&conn)?;
        let current = meta_v.unwrap_or(0).max(uv);
        if current > SCHEMA_VERSION {
            return Err(VkError::Config(format!("base v{current} plus récente que l'app (v{SCHEMA_VERSION})")));
        }

        // Sur une base toute neuve (0 page, aucune table), activer l'auto-vacuum incrémental
        // avant le premier PRAGMA d'écriture / DDL.
        let page_count: i64 = conn.pragma_query_value(None, "page_count", |r| r.get(0)).map_err(e)?;
        if page_count == 0 && !has_meta {
            conn.pragma_update(None, "auto_vacuum", "INCREMENTAL").map_err(e)?;
        }

        conn.execute_batch(CONNECTION_PRAGMAS).map_err(e)?;

        if !has_meta || current < SCHEMA_VERSION || uv < SCHEMA_VERSION || meta_v != Some(SCHEMA_VERSION) {
            migrate(&mut conn)?;
        }
        Ok(Self { conn: Mutex::new(conn), high_prio_streak: AtomicU32::new(0) })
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
        let tx = c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(e)?;
        let kind_json = serde_json::to_string(&kind).unwrap_or_default();
        if let Some(existing) = Self::find_by_sha_tx(&tx, &source.sha256, vault, pipeline, &kind_json, mirror_path)? {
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
                kind_json,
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

    fn find_by_sha_tx(
        tx: &rusqlite::Transaction<'_>,
        sha: &str,
        vault: Option<&str>,
        pipeline: &str,
        kind_json: &str,
        mirror_path: Option<&str>,
    ) -> VkResult<Option<Job>> {
        let mut st = tx
            .prepare(
                "SELECT * FROM jobs WHERE sha256=?1 AND state != 'cancelled' \
                 AND (vault IS ?2 OR vault IS NULL OR ?2 IS NULL) \
                 AND pipeline=?3 AND kind=?4",
            )
            .map_err(e)?;
        let rows = st.query_map(params![sha, vault, pipeline, kind_json], row_to_job).map_err(e)?;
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
            let mut st = c
                .prepare("SELECT * FROM jobs WHERE state='queued' ORDER BY priority DESC, created_at ASC, rowid ASC LIMIT 1")
                .map_err(e)?;
            return st.query_row([], row_to_job).optional().map_err(e);
        }
        let marks = vec!["?"; exclude.len().min(900)].join(",");
        let sql = format!(
            "SELECT * FROM jobs WHERE state='queued' AND id NOT IN ({marks}) ORDER BY priority DESC, created_at ASC, rowid ASC LIMIT 1"
        );
        let mut st = c.prepare(&sql).map_err(e)?;
        st.query_row(rusqlite::params_from_iter(exclude.iter().take(900)), row_to_job).optional().map_err(e)
    }

    fn pick_with_fairness(&self, prio_pick: Job, oldest_pick: Option<Job>) -> (Job, u32) {
        if let Some(oldest) = oldest_pick {
            if oldest.priority < prio_pick.priority {
                let streak = self.high_prio_streak.load(Ordering::Relaxed);
                if streak >= HIGH_PRIO_STREAK_LIMIT {
                    return (oldest, 0);
                }
                return (prio_pick, streak.saturating_add(1));
            }
        }
        (prio_pick, 0)
    }

    fn claim_next_runnable_inner(&self, exclude: &[JobId]) -> VkResult<Option<(Job, i64)>> {
        let mut c = self.c();
        let tx = c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(e)?;
        let (prio_pick, oldest_pick) = if exclude.is_empty() {
            let prio = tx
                .query_row(
                    "SELECT * FROM jobs WHERE state='queued' ORDER BY priority DESC, created_at ASC, rowid ASC LIMIT 1",
                    [],
                    row_to_job,
                )
                .optional()
                .map_err(e)?;
            let oldest = if prio.is_some() {
                tx.query_row("SELECT * FROM jobs WHERE state='queued' ORDER BY created_at ASC, rowid ASC LIMIT 1", [], row_to_job)
                    .optional()
                    .map_err(e)?
            } else {
                None
            };
            (prio, oldest)
        } else {
            let marks = vec!["?"; exclude.len().min(900)].join(",");
            let prio_sql = format!(
                "SELECT * FROM jobs WHERE state='queued' AND id NOT IN ({marks}) ORDER BY priority DESC, created_at ASC, rowid ASC LIMIT 1"
            );
            let prio = tx.query_row(&prio_sql, rusqlite::params_from_iter(exclude.iter().take(900)), row_to_job).optional().map_err(e)?;
            let oldest = if prio.is_some() {
                let oldest_sql =
                    format!("SELECT * FROM jobs WHERE state='queued' AND id NOT IN ({marks}) ORDER BY created_at ASC, rowid ASC LIMIT 1");
                tx.query_row(&oldest_sql, rusqlite::params_from_iter(exclude.iter().take(900)), row_to_job).optional().map_err(e)?
            } else {
                None
            };
            (prio, oldest)
        };
        let Some(prio_job) = prio_pick else {
            self.high_prio_streak.store(0, Ordering::Relaxed);
            return Ok(None);
        };
        let (mut job, next_streak) = self.pick_with_fairness(prio_job, oldest_pick);
        let now = now_iso();
        let run_id: i64 = tx
            .query_row(
                "UPDATE jobs SET state='running', updated_at=?1, acked_at=NULL, run_id=run_id+1 \
                 WHERE id=?2 AND state='queued' RETURNING run_id",
                params![now, job.id],
                |r| r.get(0),
            )
            .map_err(e)?;
        tx.commit().map_err(e)?;
        self.high_prio_streak.store(next_streak, Ordering::Relaxed);
        job.state = JobState::Running;
        job.updated_at = now;
        job.acked_at = None;
        Ok(Some((job, run_id)))
    }

    /// Réclame atomiquement (`IMMEDIATE`) le prochain job `queued` et le passe `running`.
    pub fn claim_next_runnable(&self, exclude: &[JobId]) -> VkResult<Option<Job>> {
        Ok(self.claim_next_runnable_inner(exclude)?.map(|(j, _)| j))
    }

    /// Réclame atomiquement (`IMMEDIATE`) le prochain job `queued` et renvoie `(job, run_id)`
    /// pour clôturer les écritures tardives (fencing VK-66).
    pub fn claim_next_runnable_with_run(&self) -> VkResult<Option<(Job, i64)>> {
        self.claim_next_runnable_inner(&[])
    }

    /// Prochain job `queued` aux étapes gratuites (avant `Classify`) : ne dépend pas de la
    /// fenêtre des jobs récents (pas de famine en pause globale).
    pub fn next_free_runnable(&self) -> VkResult<Option<Job>> {
        let c = self.c();
        let mut st = c
            .prepare(
                "SELECT * FROM jobs WHERE state='queued' AND stage IN ('detect','convert','archive','redact') \
                 ORDER BY priority DESC, created_at ASC, rowid ASC LIMIT 1",
            )
            .map_err(e)?;
        st.query_row([], row_to_job).optional().map_err(e)
    }

    /// Réclame atomiquement (`IMMEDIATE`) le prochain job aux étapes gratuites.
    pub fn claim_next_free_runnable(&self) -> VkResult<Option<Job>> {
        Ok(self.claim_next_free_runnable_with_run()?.map(|(j, _)| j))
    }

    /// Réclame atomiquement (`IMMEDIATE`) le prochain job aux étapes gratuites et renvoie `(job, run_id)`.
    pub fn claim_next_free_runnable_with_run(&self) -> VkResult<Option<(Job, i64)>> {
        let mut c = self.c();
        let tx = c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(e)?;
        let prio_pick = tx
            .query_row(
                "SELECT * FROM jobs WHERE state='queued' AND stage IN ('detect','convert','archive','redact') \
                 ORDER BY priority DESC, created_at ASC, rowid ASC LIMIT 1",
                [],
                row_to_job,
            )
            .optional()
            .map_err(e)?;
        let Some(prio_job) = prio_pick else {
            self.high_prio_streak.store(0, Ordering::Relaxed);
            return Ok(None);
        };
        let oldest_pick = tx
            .query_row(
                "SELECT * FROM jobs WHERE state='queued' AND stage IN ('detect','convert','archive','redact') \
                 ORDER BY created_at ASC, rowid ASC LIMIT 1",
                [],
                row_to_job,
            )
            .optional()
            .map_err(e)?;
        let (mut job, next_streak) = self.pick_with_fairness(prio_job, oldest_pick);
        let now = now_iso();
        let run_id: i64 = tx
            .query_row(
                "UPDATE jobs SET state='running', updated_at=?1, acked_at=NULL, run_id=run_id+1 \
                 WHERE id=?2 AND state='queued' RETURNING run_id",
                params![now, job.id],
                |r| r.get(0),
            )
            .map_err(e)?;
        tx.commit().map_err(e)?;
        self.high_prio_streak.store(next_streak, Ordering::Relaxed);
        job.state = JobState::Running;
        job.updated_at = now;
        job.acked_at = None;
        Ok(Some((job, run_id)))
    }

    /// Accepte et réclame une révision précise du plan dans la même transaction.
    pub fn claim_for_apply(&self, id: &str, expected_plan: &[u8], edited: Option<&WritePlan>) -> VkResult<Job> {
        self.claim_for_apply_with_run(id, expected_plan, edited).map(|(j, _)| j)
    }

    /// Accepte et réclame une révision précise du plan, en enregistrant `approved_plan_sha`
    /// et en renvoyant `(job, run_id)` dans la même transaction `IMMEDIATE`.
    pub fn claim_for_apply_with_run(&self, id: &str, expected_plan: &[u8], edited: Option<&WritePlan>) -> VkResult<(Job, i64)> {
        let edited = edited.map(serde_json::to_vec).transpose().map_err(|x| VkError::Other(x.to_string()))?;
        let mut c = self.c();
        let tx = c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(e)?;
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
        let final_plan = edited.as_deref().unwrap_or(expected_plan);
        let plan_sha = sha256_hex(final_plan);
        if let Some(bytes) = edited.as_deref() {
            tx.execute("UPDATE artifacts SET value=?2 WHERE job_id=?1 AND key='plan'", params![id, bytes]).map_err(e)?;
        }
        tx.execute("INSERT OR REPLACE INTO artifacts(job_id,key,value) VALUES(?1,'approved',?2)", params![id, b"true".as_slice()])
            .map_err(e)?;
        tx.execute(
            "INSERT OR REPLACE INTO artifacts(job_id,key,value) VALUES(?1,'approved_plan_sha',?2)",
            params![id, plan_sha.as_bytes()],
        )
        .map_err(e)?;
        let now = now_iso();
        let run_id: i64 = tx
            .query_row(
                "UPDATE jobs SET state='running', stage='apply', updated_at=?1, acked_at=NULL, run_id=run_id+1, \
                 crash_recoveries=CASE WHEN stage != 'apply' THEN 0 ELSE crash_recoveries END, \
                 crash_stage=CASE WHEN stage != 'apply' THEN NULL ELSE crash_stage END \
                 WHERE id=?2 AND state='needs_review' RETURNING run_id",
                params![now, id],
                |r| r.get(0),
            )
            .map_err(e)?;
        tx.commit().map_err(e)?;
        job.state = JobState::Running;
        job.stage = Stage::Apply;
        job.updated_at = now;
        job.acked_at = None;
        Ok((job, run_id))
    }

    /// Replace atomiquement le plan, révoque l'approbation (`approved` et `approved_plan_sha`)
    /// et renvoie le job en revue (`needs_review` / `review`) avec `run_id` incrémenté.
    pub fn rebase_plan_for_review(&self, id: &str, plan_bytes: &[u8], msg: &str) -> VkResult<Option<Job>> {
        let mut c = self.c();
        let tx = c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(e)?;
        let updated = tx
            .query_row(
                "UPDATE jobs SET state='needs_review', stage='review', last_error=?2, updated_at=?3, \
                 acked_at=NULL, run_id=run_id+1, \
                 crash_recoveries=CASE WHEN stage != 'review' THEN 0 ELSE crash_recoveries END, \
                 crash_stage=CASE WHEN stage != 'review' THEN NULL ELSE crash_stage END \
                 WHERE id=?1 AND state != 'cancelled' RETURNING *",
                params![id, msg, now_iso()],
                row_to_job,
            )
            .optional()
            .map_err(e)?;
        let Some(job) = updated else {
            return Ok(None);
        };
        tx.execute("INSERT OR REPLACE INTO artifacts(job_id,key,value) VALUES(?1,'plan',?2)", params![id, plan_bytes]).map_err(e)?;
        tx.execute("DELETE FROM artifacts WHERE job_id=?1 AND key IN ('approved','approved_plan_sha')", [id]).map_err(e)?;
        tx.commit().map_err(e)?;
        Ok(Some(job))
    }

    pub fn reject_review(&self, id: &str) -> VkResult<Job> {
        self.c()
            .query_row(
                "UPDATE jobs SET state='cancelled', last_error='rejeté en revue', acked_at=NULL, updated_at=?2, run_id=run_id+1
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

    /// Jobs d'un état et d'une étape donnés (sans limite), du plus ancien au plus récent.
    pub fn list_in_state_and_stage(&self, state: JobState, stage: Stage) -> VkResult<Vec<Job>> {
        let c = self.c();
        let mut st = c.prepare("SELECT * FROM jobs WHERE state=?1 AND stage=?2 ORDER BY created_at ASC").map_err(e)?;
        let rows = st.query_map(params![state.as_str(), stage.as_str()], row_to_job).map_err(e)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(e)
    }

    /// Identifiant d'exécution courant (`run_id`) d'un job pour le fencing des workers.
    pub fn job_run_id(&self, id: &str) -> VkResult<Option<i64>> {
        self.c().query_row("SELECT run_id FROM jobs WHERE id=?1", [id], |r| r.get(0)).optional().map_err(e)
    }

    pub fn update(&self, job: &Job) -> VkResult<Job> {
        let mut j = job.clone();
        j.updated_at = now_iso();
        self.c()
            .execute(
                "UPDATE jobs SET state=?2, stage=?3, attempts=?4, priority=?5, est_tokens=?6, vault=?7, last_error=?8, updated_at=?9, pipeline=?10, \
                 acked_at=CASE WHEN ?2 = 'failed' THEN acked_at ELSE NULL END, \
                 crash_recoveries=CASE WHEN stage != ?3 THEN 0 ELSE crash_recoveries END, \
                 crash_stage=CASE WHEN stage != ?3 THEN NULL ELSE crash_stage END \
                 WHERE id=?1",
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
                "UPDATE jobs SET state=?2, stage=?3, attempts=?4, est_tokens=?5, vault=?6, last_error=?7, updated_at=?8, pipeline=?9, \
                 acked_at=CASE WHEN ?2='failed' THEN acked_at ELSE NULL END, \
                 crash_recoveries=CASE WHEN stage != ?3 THEN 0 ELSE crash_recoveries END, \
                 crash_stage=CASE WHEN stage != ?3 THEN NULL ELSE crash_stage END \
                 WHERE id=?1 AND state != 'cancelled' RETURNING *",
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

    /// Met à jour un job uniquement si son `run_id` correspond encore et qu'il n'est pas annulé.
    pub fn update_for_run(&self, job: &Job, run_id: i64) -> VkResult<bool> {
        let changed = self
            .c()
            .execute(
                "UPDATE jobs SET state=?2, stage=?3, attempts=?4, est_tokens=?5, vault=?6, last_error=?7, updated_at=?8, pipeline=?9, \
                 acked_at=CASE WHEN ?2='failed' THEN acked_at ELSE NULL END, \
                 crash_recoveries=CASE WHEN stage != ?3 THEN 0 ELSE crash_recoveries END, \
                 crash_stage=CASE WHEN stage != ?3 THEN NULL ELSE crash_stage END \
                 WHERE id=?1 AND run_id=?10 AND state != 'cancelled'",
                params![
                    job.id,
                    job.state.as_str(),
                    job.stage.as_str(),
                    job.attempts,
                    job.est_tokens as i64,
                    job.vault,
                    job.last_error,
                    now_iso(),
                    job.pipeline,
                    run_id
                ],
            )
            .map_err(e)?;
        Ok(changed > 0)
    }

    /// Relance le job et restaure son brut dans la même transaction.
    /// Si la source manque, conserve l'état et enregistre le motif.
    pub fn update_retry(&self, before: &Job, raw: Option<&[u8]>, error: Option<&str>) -> VkResult<Option<Job>> {
        let mut c = self.c();
        let tx = c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(e)?;
        let (state, attempts) = if error.is_some() { (before.state, before.attempts) } else { (JobState::Queued, 0) };
        let changed = tx
            .execute(
                "UPDATE jobs SET state=?2, attempts=?3, last_error=?4, updated_at=?5, \
                 acked_at=CASE WHEN ?2 = 'failed' THEN acked_at ELSE NULL END, \
                 crash_recoveries=CASE WHEN ?4 IS NULL THEN 0 ELSE crash_recoveries END, \
                 crash_stage=CASE WHEN ?4 IS NULL THEN NULL ELSE crash_stage END, \
                 run_id=run_id+1 \
                 WHERE id=?1 AND state=?6 AND stage=?7 AND attempts=?8 AND last_error IS ?9 \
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

    /// Supprime les gros artefacts transitoires (`raw`, `doc`, `redacted`) d'un job en échec (`failed`).
    pub fn delete_transient_artifacts_for_failed(&self, job_id: &str) -> VkResult<usize> {
        self.c()
            .execute(
                "DELETE FROM artifacts WHERE job_id=?1 AND key IN ('raw','doc','redacted') \
                 AND EXISTS (SELECT 1 FROM jobs WHERE id=?1 AND state='failed')",
                [job_id],
            )
            .map_err(e)
    }

    /// Statistiques de stockage de la base SQLite (pages, freelist, auto_vacuum, taille des artefacts).
    pub fn storage_stats(&self) -> VkResult<StorageStats> {
        let c = self.c();
        let page_count: i64 = c.pragma_query_value(None, "page_count", |r| r.get(0)).map_err(e)?;
        let freelist_count: i64 = c.pragma_query_value(None, "freelist_count", |r| r.get(0)).map_err(e)?;
        let page_size: i64 = c.pragma_query_value(None, "page_size", |r| r.get(0)).map_err(e)?;
        let auto_vacuum: i64 = c.pragma_query_value(None, "auto_vacuum", |r| r.get(0)).map_err(e)?;
        let artifacts_by_key = {
            let mut st = c
                .prepare(
                    "SELECT key, COALESCE(SUM(LENGTH(value)), 0) FROM artifacts GROUP BY key ORDER BY SUM(LENGTH(value)) DESC, key ASC",
                )
                .map_err(e)?;
            let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as u64))).map_err(e)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(e)?
        };
        let artifacts_by_state = {
            let mut st = c
                .prepare(
                    "SELECT j.state, COALESCE(SUM(LENGTH(a.value)), 0) \
                     FROM artifacts a JOIN jobs j ON j.id = a.job_id \
                     GROUP BY j.state ORDER BY SUM(LENGTH(a.value)) DESC, j.state ASC",
                )
                .map_err(e)?;
            let rows = st.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as u64))).map_err(e)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(e)?
        };
        Ok(StorageStats {
            page_count: page_count.max(0) as u64,
            freelist_count: freelist_count.max(0) as u64,
            page_size: page_size.max(0) as u64,
            auto_vacuum: auto_vacuum.max(0) as u32,
            artifacts_by_key,
            artifacts_by_state,
        })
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

    /// Un autre job non annulé référence-t-il exactement la même archive `(vault, archive_rel)` ?
    pub fn other_live_job_with_archive(&self, vault: &str, archive_rel: &str, exclude: &str) -> VkResult<bool> {
        let json_rel = serde_json::to_vec(archive_rel).map_err(|err| VkError::Other(err.to_string()))?;
        let raw_rel = archive_rel.as_bytes();
        let c = self.c();
        let mut st = c
            .prepare(
                "SELECT av.value, j.vault \
                 FROM jobs j \
                 JOIN artifacts a ON a.job_id = j.id AND a.key = 'archive' \
                 LEFT JOIN artifacts av ON av.job_id = j.id AND av.key = 'archive_vault' \
                 WHERE j.id != ?1 AND j.state != 'cancelled' AND (a.value = ?2 OR a.value = ?3)",
            )
            .map_err(e)?;
        let rows = st
            .query_map(params![exclude, json_rel, raw_rel], |r| Ok((r.get::<_, Option<Vec<u8>>>(0)?, r.get::<_, Option<String>>(1)?)))
            .map_err(e)?;
        for row in rows {
            let (av_bytes, job_vault) = row.map_err(e)?;
            let effective_vault = av_bytes.as_deref().and_then(decode_artifact_string).or(job_vault);
            if effective_vault.as_deref() == Some(vault) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Nombre de purges enregistrées pour un job.
    pub fn purge_count(&self, job: &str) -> VkResult<u64> {
        self.c().query_row("SELECT COUNT(*) FROM purges WHERE job_id=?1", [job], |r| r.get::<_, i64>(0)).map(|n| n as u64).map_err(e)
    }

    pub fn set_state(&self, id: &str, state: JobState, err: Option<&str>) -> VkResult<Option<Job>> {
        self.c()
            .query_row(
                "UPDATE jobs SET state=?2, last_error=?3, updated_at=?4, \
                 acked_at=CASE WHEN ?2='failed' THEN acked_at ELSE NULL END, \
                 run_id=CASE WHEN ?2='cancelled' THEN run_id+1 ELSE run_id END \
                 WHERE id=?1 RETURNING *",
                params![id, state.as_str(), err, now_iso()],
                row_to_job,
            )
            .optional()
            .map_err(e)
    }

    /// Transition CAS d'état : ne modifie le job que s'il est encore dans l'état `expected`.
    pub fn transition_state(&self, id: &str, expected: JobState, next: JobState, err: Option<&str>) -> VkResult<Option<Job>> {
        self.c()
            .query_row(
                "UPDATE jobs SET state=?3, last_error=?4, updated_at=?5, \
                 acked_at=CASE WHEN ?3='failed' THEN acked_at ELSE NULL END, \
                 run_id=CASE WHEN ?3='cancelled' THEN run_id+1 ELSE run_id END \
                 WHERE id=?1 AND state=?2 RETURNING *",
                params![id, expected.as_str(), next.as_str(), err, now_iso()],
                row_to_job,
            )
            .optional()
            .map_err(e)
    }

    /// Reprise après crash avec détection de boucle : un premier crash à une étape donnée
    /// remet le job en `queued`, un second crash à la même étape le met en quarantaine (`failed`).
    pub fn recover_detailed(&self) -> VkResult<Vec<RecoveredJob>> {
        let mut c = self.c();
        let tx = c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(e)?;
        let running: Vec<(String, String, u32, Option<String>)> = {
            let mut st = tx
                .prepare("SELECT id, stage, crash_recoveries, crash_stage FROM jobs WHERE state='running' ORDER BY created_at ASC")
                .map_err(e)?;
            let rows = st
                .query_map([], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?.max(0) as u32, r.get::<_, Option<String>>(3)?))
                })
                .map_err(e)?;
            rows.collect::<Result<_, _>>().map_err(e)?
        };
        let now = now_iso();
        let mut recovered = Vec::with_capacity(running.len());
        for (id, stage_str, crash_recoveries, crash_stage) in running {
            let stage = Stage::parse(&stage_str).ok_or_else(|| VkError::Other(format!("étape inconnue : {stage_str}")))?;
            let next = if crash_stage.as_deref() == Some(stage.as_str()) { crash_recoveries.saturating_add(1) } else { 1 };
            let quarantined = next >= 2;
            if quarantined {
                let err =
                    format!("interruption répétée ({next}×) à l'étape {} : mis en quarantaine (relance manuelle requise)", stage.as_str());
                tx.execute(
                    "UPDATE jobs SET state='failed', last_error=?2, updated_at=?3, \
                     crash_recoveries=?4, crash_stage=?5, run_id=run_id+1 \
                     WHERE id=?1 AND state='running'",
                    params![id, err, now, next as i64, stage.as_str()],
                )
                .map_err(e)?;
            } else {
                tx.execute(
                    "UPDATE jobs SET state='queued', updated_at=?2, \
                     crash_recoveries=?3, crash_stage=?4, run_id=run_id+1 \
                     WHERE id=?1 AND state='running'",
                    params![id, now, next as i64, stage.as_str()],
                )
                .map_err(e)?;
            }
            recovered.push(RecoveredJob { id, stage, quarantined, crash_recoveries: next });
        }
        tx.commit().map_err(e)?;
        Ok(recovered)
    }

    /// Reprise après crash : un job resté `running` repart en `queued`
    /// (ou est mis en quarantaine `failed` après 2 interruptions à la même étape).
    pub fn recover(&self) -> VkResult<usize> {
        self.recover_detailed().map(|v| v.len())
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

    /// Écrit un lot d'artefacts dans une unique transaction `IMMEDIATE`.
    pub fn put_artifacts(&self, job: &str, entries: &[(&str, &[u8])]) -> VkResult<()> {
        let mut c = self.c();
        let tx = c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(e)?;
        for (k, v) in entries {
            tx.execute("INSERT OR REPLACE INTO artifacts(job_id,key,value) VALUES(?1,?2,?3)", params![job, k, v]).map_err(e)?;
        }
        tx.commit().map_err(e)?;
        Ok(())
    }

    /// Écrit un artefact uniquement si le job existe, porte `run_id` et n'est pas annulé (atomique).
    pub fn put_artifact_for_run(&self, job: &str, run_id: i64, key: &str, bytes: &[u8]) -> VkResult<bool> {
        let mut c = self.c();
        let tx = c.transaction_with_behavior(TransactionBehavior::Immediate).map_err(e)?;
        let alive: bool = tx
            .query_row("SELECT EXISTS(SELECT 1 FROM jobs WHERE id=?1 AND run_id=?2 AND state != 'cancelled')", params![job, run_id], |r| {
                r.get(0)
            })
            .map_err(e)?;
        if !alive {
            return Ok(false);
        }
        tx.execute("INSERT OR REPLACE INTO artifacts(job_id,key,value) VALUES(?1,?2,?3)", params![job, key, bytes]).map_err(e)?;
        tx.commit().map_err(e)?;
        Ok(true)
    }

    /// Version JSON de [`Queue::put_artifact_for_run`].
    pub fn put_json_for_run<T: serde::Serialize>(&self, job: &str, run_id: i64, key: &str, v: &T) -> VkResult<bool> {
        let bytes = serde_json::to_vec(v).map_err(|x| VkError::Other(x.to_string()))?;
        self.put_artifact_for_run(job, run_id, key, &bytes)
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
        self.list_states_paged(states, limit, 0)
    }

    /// Jobs dont l'état est dans `states`, paginés (`limit`, `offset`), plus récents d'abord.
    pub fn list_states_paged(&self, states: &[JobState], limit: usize, offset: usize) -> VkResult<Vec<Job>> {
        if states.is_empty() || limit == 0 {
            return Ok(vec![]);
        }
        let c = self.c();
        let marks = (1..=states.len()).map(|i| format!("?{i}")).collect::<Vec<_>>().join(",");
        let limit_idx = states.len() + 1;
        let offset_idx = states.len() + 2;
        let sql = format!(
            "SELECT * FROM jobs WHERE state IN ({marks}) ORDER BY updated_at DESC, rowid DESC LIMIT ?{limit_idx} OFFSET ?{offset_idx}"
        );
        let mut p: Vec<rusqlite::types::Value> = states.iter().map(|s| rusqlite::types::Value::Text(s.as_str().into())).collect();
        p.push(rusqlite::types::Value::Integer(limit.min(10_000) as i64));
        p.push(rusqlite::types::Value::Integer(offset.min(i64::MAX as usize) as i64));
        let mut st = c.prepare(&sql).map_err(e)?;
        let rows = st.query_map(rusqlite::params_from_iter(p.iter()), row_to_job).map_err(e)?;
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

    /// Enregistre durablement (`synchronous = FULL`) l'intention d'annuler une entrée `undo`
    /// avant de toucher au disque (VK-68).
    pub fn begin_undo_revert(&self, undo_id: i64) -> VkResult<()> {
        self.durable(|c| {
            c.execute("UPDATE undo SET reverting=1 WHERE id=?1 AND reverted=0", [undo_id]).map_err(e)?;
            Ok(())
        })
    }

    /// Finalise durablement (`synchronous = FULL`) une annulation d'entrée `undo` (VK-68).
    pub fn finish_undo_revert(&self, undo_id: i64) -> VkResult<()> {
        self.durable(|c| {
            c.execute("UPDATE undo SET reverted=1, reverting=0 WHERE id=?1", [undo_id]).map_err(e)?;
            Ok(())
        })
    }

    /// Liste les annulations interrompues en cours (`reverted=0 AND reverting=1`) :
    /// `(id, job_id, vault, entry_json)`.
    pub fn pending_reverts(&self) -> VkResult<Vec<(i64, String, String, String)>> {
        let c = self.c();
        let mut st = c.prepare("SELECT id, job_id, vault, entry FROM undo WHERE reverted=0 AND reverting=1 ORDER BY id DESC").map_err(e)?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).map_err(e)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(e)
    }

    pub fn mark_reverted(&self, undo_id: i64) -> VkResult<()> {
        self.c().execute("UPDATE undo SET reverted=1, reverting=0 WHERE id=?1", [undo_id]).map_err(e)?;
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

fn decode_artifact_string(bytes: &[u8]) -> Option<String> {
    serde_json::from_slice::<String>(bytes).ok().or_else(|| std::str::from_utf8(bytes).ok().map(String::from))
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
            assert_eq!(v, SCHEMA_VERSION.to_string());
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

    #[test]
    fn future_db_is_rejected_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("future.db");
        {
            let c = Connection::open(&path).unwrap();
            c.pragma_update(None, "journal_mode", "DELETE").unwrap();
            c.execute("CREATE TABLE custom_future (x INTEGER)", []).unwrap();
            c.pragma_update(None, "user_version", SCHEMA_VERSION + 1).unwrap();
        }
        let err = Queue::open(&path).err().expect("future DB must be rejected");
        assert!(matches!(err, VkError::Config(_)), "expected Config error, got {err:?}");

        let c = Connection::open(&path).unwrap();
        let jm: String = c.pragma_query_value(None, "journal_mode", |r| r.get(0)).unwrap();
        assert_eq!(jm.to_lowercase(), "delete", "journal_mode must not be altered");
        let uv: i64 = c.pragma_query_value(None, "user_version", |r| r.get(0)).unwrap();
        assert_eq!(uv, SCHEMA_VERSION + 1);
        let tables: Vec<String> = {
            let mut st = c.prepare("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name").unwrap();
            st.query_map([], |r| r.get(0)).unwrap().collect::<Result<_, _>>().unwrap()
        };
        assert_eq!(tables, vec!["custom_future".to_string()], "no tables must be created");
    }

    #[test]
    fn concurrent_open_migrates_v1_to_v3_with_rows_and_cloud_backfill() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("v1.db");
        {
            let c = Connection::open(&path).unwrap();
            let src_json = serde_json::to_string(&src("abc")).unwrap();
            c.execute_batch(
                "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                 CREATE TABLE jobs (id TEXT PRIMARY KEY, kind TEXT NOT NULL, source TEXT NOT NULL, sha256 TEXT NOT NULL,
                  state TEXT NOT NULL, stage TEXT NOT NULL, attempts INTEGER NOT NULL DEFAULT 0, priority INTEGER NOT NULL DEFAULT 0,
                  est_tokens INTEGER NOT NULL DEFAULT 0, vault TEXT, pipeline TEXT NOT NULL, last_error TEXT,
                  created_at TEXT NOT NULL, updated_at TEXT NOT NULL);
                 CREATE TABLE usage (id INTEGER PRIMARY KEY AUTOINCREMENT, provider TEXT NOT NULL, model TEXT NOT NULL,
                  input_tokens INTEGER NOT NULL, output_tokens INTEGER NOT NULL, cached_tokens INTEGER NOT NULL,
                  cost REAL NOT NULL, measured INTEGER NOT NULL, job_id TEXT, at TEXT NOT NULL, latency_ms INTEGER NOT NULL);
                 CREATE TABLE undo (id INTEGER PRIMARY KEY AUTOINCREMENT, job_id TEXT NOT NULL, vault TEXT NOT NULL,
                  entry TEXT NOT NULL, applied_at TEXT NOT NULL, reverted INTEGER NOT NULL DEFAULT 0);
                 CREATE TABLE note_embeddings (vault TEXT NOT NULL, path TEXT NOT NULL, model TEXT NOT NULL,
                  dims INTEGER NOT NULL, vec BLOB NOT NULL, fingerprint TEXT NOT NULL, PRIMARY KEY (vault, path));
                 INSERT INTO meta VALUES('schema','1');
                 INSERT INTO usage(provider,model,input_tokens,output_tokens,cached_tokens,cost,measured,job_id,at,latency_ms)
                  VALUES('cloud_p','m',10,5,0,0.42,1,NULL,'2026-11-01T00:00:00Z',10),
                        ('local_p','m',10,5,0,0.0,1,NULL,'2026-11-01T00:00:00Z',10);",
            )
            .unwrap();
            c.execute(
                "INSERT INTO jobs VALUES('j1','\"ingest\"',?1,'abc','queued','detect',0,0,0,'main','default',NULL,'2026-01-01T00:00:00Z','2026-01-01T00:00:00Z')",
                [src_json],
            )
            .unwrap();
        }
        let barrier = std::sync::Barrier::new(2);
        let (q1, q2) = std::thread::scope(|s| {
            let t1 = s.spawn(|| {
                barrier.wait();
                Queue::open(&path)
            });
            barrier.wait();
            let r2 = Queue::open(&path);
            (t1.join().unwrap().unwrap(), r2.unwrap())
        });
        assert_eq!(q1.get("j1").unwrap().unwrap().id, "j1");
        assert_eq!(q2.get("j1").unwrap().unwrap().id, "j1");
        let c = q1.c();
        let uv: i64 = c.pragma_query_value(None, "user_version", |r| r.get(0)).unwrap();
        assert_eq!(uv, SCHEMA_VERSION);
        let cloud_paid: i64 = c.query_row("SELECT cloud FROM usage WHERE provider='cloud_p'", [], |r| r.get(0)).unwrap();
        let cloud_free: i64 = c.query_row("SELECT cloud FROM usage WHERE provider='local_p'", [], |r| r.get(0)).unwrap();
        assert_eq!(cloud_paid, 1);
        assert_eq!(cloud_free, 0);
        assert!(has_column(&c, "jobs", "crash_recoveries").unwrap());
        assert!(has_column(&c, "jobs", "crash_stage").unwrap());
        assert!(has_column(&c, "jobs", "run_id").unwrap());
        assert!(has_column(&c, "undo", "reverting").unwrap());
        assert!(has_column(&c, "note_embeddings", "origin").unwrap());
    }

    #[test]
    fn recover_detects_crash_loop_and_resets_on_stage_advance_or_retry() {
        let q = Queue::open_in_memory().unwrap();
        let (job, _) = q.enqueue(JobKind::Ingest, src("cl1"), "p", None, 0, 1).unwrap();

        // 1st crash at Detect -> requeued
        q.claim_next_runnable(&[]).unwrap().unwrap();
        let r1 = q.recover_detailed().unwrap();
        assert_eq!(r1.len(), 1);
        assert!(!r1[0].quarantined);
        assert_eq!(r1[0].crash_recoveries, 1);
        assert_eq!(r1[0].stage, Stage::Detect);
        assert_eq!(q.get(&job.id).unwrap().unwrap().state, JobState::Queued);

        // Advance stage via update_for_run -> resets counter
        let (mut claimed, run_id) = q.claim_next_runnable_with_run().unwrap().unwrap();
        claimed.stage = Stage::Convert;
        assert!(q.update_for_run(&claimed, run_id).unwrap());

        // 1st crash at Convert -> requeued (counter was reset!)
        let r2 = q.recover_detailed().unwrap();
        assert!(!r2[0].quarantined);
        assert_eq!(r2[0].crash_recoveries, 1);
        assert_eq!(r2[0].stage, Stage::Convert);

        // 2nd crash at Convert -> quarantined to Failed
        q.claim_next_runnable(&[]).unwrap().unwrap();
        let r3 = q.recover_detailed().unwrap();
        assert!(r3[0].quarantined);
        assert_eq!(r3[0].crash_recoveries, 2);
        let failed = q.get(&job.id).unwrap().unwrap();
        assert_eq!(failed.state, JobState::Failed);
        assert!(failed.last_error.as_deref().unwrap_or("").contains("quarantaine"));

        // Explicit retry via update_retry resets crash counter
        let retried = q.update_retry(&failed, None, None).unwrap().unwrap();
        assert_eq!(retried.state, JobState::Queued);
        q.claim_next_runnable(&[]).unwrap().unwrap();
        let r4 = q.recover_detailed().unwrap();
        assert!(!r4[0].quarantined);
        assert_eq!(r4[0].crash_recoveries, 1);
    }

    #[test]
    fn storage_stats_and_incremental_vacuum_shrink_freelist() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("vac.db");
        let q = Queue::open(&path).unwrap();
        let (job, _) = q.enqueue(JobKind::Ingest, src("vac1"), "p", Some("main"), 0, 1).unwrap();
        let big = vec![b'x'; 256 * 1024];
        q.put_artifacts(&job.id, &[("raw", &big), ("plan", b"{\"ok\":true}")]).unwrap();

        let stats = q.storage_stats().unwrap();
        assert!(stats.page_count > 0);
        assert!(stats.page_size > 0);
        assert_eq!(stats.auto_vacuum, 2, "new DB must enable INCREMENTAL auto_vacuum");
        assert!(stats.artifacts_by_key.iter().any(|(k, sz)| k == "raw" && *sz == big.len() as u64));
        assert!(stats.artifacts_by_state.iter().any(|(s, sz)| s == "queued" && *sz > big.len() as u64));

        // delete_transient_artifacts_for_failed ignores non-failed jobs, deletes for failed jobs
        assert_eq!(q.delete_transient_artifacts_for_failed(&job.id).unwrap(), 0);
        q.set_state(&job.id, JobState::Failed, Some("err")).unwrap();
        assert_eq!(q.delete_transient_artifacts_for_failed(&job.id).unwrap(), 1);
        assert!(q.get_artifact(&job.id, "raw").unwrap().is_none());
        assert!(q.get_artifact(&job.id, "plan").unwrap().is_some());

        let before = q.storage_stats().unwrap();
        assert!(before.freelist_count > 0, "deleting large artifact should produce freelist pages");
        q.incremental_vacuum(before.freelist_count as usize).unwrap();
        let after = q.storage_stats().unwrap();
        assert!(after.freelist_count < before.freelist_count, "incremental_vacuum must shrink freelist_count");
    }

    #[test]
    fn other_live_job_with_archive_checks_exact_vault_and_path() {
        let q = Queue::open_in_memory().unwrap();
        let (j1, _) = q.enqueue(JobKind::Ingest, src("same_sha"), "p1", Some("main"), 0, 1).unwrap();
        let (j2, _) = q.enqueue(JobKind::Ingest, src("same_sha"), "p2", Some("main"), 0, 1).unwrap();

        q.put_json(&j1.id, "archive", &"99-Archive/2026/a.pdf").unwrap();
        q.put_json(&j2.id, "archive", &"99-Archive/2026/b.pdf").unwrap();
        // Different archive paths despite identical SHA-256 -> false
        assert!(!q.other_live_job_with_archive("main", "99-Archive/2026/a.pdf", &j1.id).unwrap());

        // Same archive path and same vault -> true
        q.put_json(&j2.id, "archive", &"99-Archive/2026/a.pdf").unwrap();
        assert!(q.other_live_job_with_archive("main", "99-Archive/2026/a.pdf", &j1.id).unwrap());

        // archive_vault overrides jobs.vault
        q.put_json(&j2.id, "archive_vault", &"other").unwrap();
        assert!(!q.other_live_job_with_archive("main", "99-Archive/2026/a.pdf", &j1.id).unwrap());
        assert!(q.other_live_job_with_archive("other", "99-Archive/2026/a.pdf", &j1.id).unwrap());

        // Cancelled job is ignored
        q.set_state(&j2.id, JobState::Cancelled, None).unwrap();
        assert!(!q.other_live_job_with_archive("other", "99-Archive/2026/a.pdf", &j1.id).unwrap());
    }

    #[test]
    fn transition_state_cas_respects_concurrent_cancel_and_list_in_state_and_stage() {
        let q = Queue::open_in_memory().unwrap();
        let (j, _) = q.enqueue(JobKind::Ingest, src("cas1"), "p", None, 0, 1).unwrap();
        assert_eq!(q.list_in_state_and_stage(JobState::Queued, Stage::Detect).unwrap().len(), 1);
        assert!(q.list_in_state_and_stage(JobState::Queued, Stage::Classify).unwrap().is_empty());

        assert!(q.transition_state(&j.id, JobState::Queued, JobState::Running, None).unwrap().is_some());
        q.set_state(&j.id, JobState::Cancelled, Some("user")).unwrap();
        assert!(q.transition_state(&j.id, JobState::Running, JobState::Applied, None).unwrap().is_none());
        assert_eq!(q.get(&j.id).unwrap().unwrap().state, JobState::Cancelled);
    }

    #[test]
    fn dedup_distinguishes_pipeline_and_kind() {
        let q = Queue::open_in_memory().unwrap();
        let (j1, c1) = q.enqueue(JobKind::Ingest, src("dup_pk"), "pipe_a", Some("main"), 0, 1).unwrap();
        let (j2, c2) = q.enqueue(JobKind::Ingest, src("dup_pk"), "pipe_a", Some("main"), 0, 1).unwrap();
        assert!(c1 && !c2 && j1.id == j2.id);

        let (j3, c3) = q.enqueue(JobKind::Ingest, src("dup_pk"), "pipe_b", Some("main"), 0, 1).unwrap();
        assert!(c3 && j3.id != j1.id);

        let (j4, c4) = q.enqueue(JobKind::Text, src("dup_pk"), "pipe_a", Some("main"), 0, 1).unwrap();
        assert!(c4 && j4.id != j1.id && j4.id != j3.id);
    }

    #[test]
    fn anti_starvation_claims_low_priority_within_five_claims() {
        // Test claim_next_runnable
        let q = Queue::open_in_memory().unwrap();
        let (low, _) = q.enqueue(JobKind::Ingest, src("low_run"), "p", None, 0, 1).unwrap();
        let mut claimed_low_at = None;
        for i in 1..=6 {
            q.enqueue(JobKind::Ingest, src(&format!("hi_run_{i}")), "p", None, 10, 1).unwrap();
            let picked = q.claim_next_runnable(&[]).unwrap().unwrap();
            if picked.id == low.id {
                claimed_low_at = Some(i);
                break;
            }
        }
        assert!(claimed_low_at.is_some_and(|n| n <= 5), "low-prio job starved in claim_next_runnable: {claimed_low_at:?}");

        // Test claim_next_free_runnable
        let q2 = Queue::open_in_memory().unwrap();
        let (low2, _) = q2.enqueue(JobKind::Ingest, src("low_free"), "p", None, 0, 1).unwrap();
        let mut claimed_low_free_at = None;
        for i in 1..=6 {
            q2.enqueue(JobKind::Ingest, src(&format!("hi_free_{i}")), "p", None, 10, 1).unwrap();
            let picked = q2.claim_next_free_runnable().unwrap().unwrap();
            if picked.id == low2.id {
                claimed_low_free_at = Some(i);
                break;
            }
        }
        assert!(claimed_low_free_at.is_some_and(|n| n <= 5), "low-prio job starved in claim_next_free_runnable: {claimed_low_free_at:?}");
    }

    #[test]
    fn claim_for_apply_stores_plan_sha_and_rebase_revokes_approval() {
        let q = Queue::open_in_memory().unwrap();
        let (j, _) = q.enqueue_at(JobKind::Ingest, src("plan1"), "p", Some("main"), 0, 1, Stage::Review, JobState::NeedsReview).unwrap();
        let plan_v1 = br#"{"job_id":"x","vault":"main","ops":[]}"#;
        q.put_artifact(&j.id, "plan", plan_v1).unwrap();

        let (claimed, run1) = q.claim_for_apply_with_run(&j.id, plan_v1, None).unwrap();
        assert_eq!(claimed.state, JobState::Running);
        assert_eq!(claimed.stage, Stage::Apply);
        assert_eq!(q.job_run_id(&j.id).unwrap(), Some(run1));
        let stored_sha = String::from_utf8(q.get_artifact(&j.id, "approved_plan_sha").unwrap().unwrap()).unwrap();
        assert_eq!(stored_sha, sha256_hex(plan_v1));

        let plan_v2 = br#"{"job_id":"x","vault":"main","ops":[{"op":"noop"}]}"#;
        let rebased = q.rebase_plan_for_review(&j.id, plan_v2, "conflit détecté").unwrap().unwrap();
        assert_eq!(rebased.state, JobState::NeedsReview);
        assert_eq!(rebased.stage, Stage::Review);
        assert_eq!(rebased.last_error.as_deref(), Some("conflit détecté"));
        assert_eq!(q.get_artifact(&j.id, "plan").unwrap().as_deref(), Some(plan_v2.as_slice()));
        assert!(q.get_artifact(&j.id, "approved").unwrap().is_none());
        assert!(q.get_artifact(&j.id, "approved_plan_sha").unwrap().is_none());
        assert!(q.job_run_id(&j.id).unwrap().unwrap() > run1);
    }

    #[test]
    fn run_id_fencing_blocks_stale_worker_after_cancel_and_retry() {
        let q = Queue::open_in_memory().unwrap();
        let (j, _) = q.enqueue(JobKind::Ingest, src("fence1"), "p", None, 0, 1).unwrap();
        let (mut claimed, stale_run) = q.claim_next_runnable_with_run().unwrap().unwrap();
        assert_eq!(q.job_run_id(&j.id).unwrap(), Some(stale_run));

        // Cancel and retry -> run_id advances
        let cancelled = q.set_state(&j.id, JobState::Cancelled, Some("stop")).unwrap().unwrap();
        assert!(q.job_run_id(&j.id).unwrap().unwrap() > stale_run);
        let retried = q.update_retry(&cancelled, None, None).unwrap().unwrap();
        assert_eq!(retried.state, JobState::Queued);
        let (active_job, active_run) = q.claim_next_runnable_with_run().unwrap().unwrap();
        assert!(active_run > stale_run);

        // Stale worker cannot update job or write artifact
        claimed.stage = Stage::Classify;
        assert!(!q.update_for_run(&claimed, stale_run).unwrap());
        assert!(!q.put_artifact_for_run(&j.id, stale_run, "stale_key", b"bad").unwrap());
        assert!(q.get_artifact(&j.id, "stale_key").unwrap().is_none());

        // Active worker succeeds
        let mut ok_job = active_job;
        ok_job.stage = Stage::Convert;
        assert!(q.update_for_run(&ok_job, active_run).unwrap());
        assert!(q.put_artifact_for_run(&j.id, active_run, "fresh_key", b"ok").unwrap());
        assert_eq!(q.get_artifact(&j.id, "fresh_key").unwrap().as_deref(), Some(b"ok".as_slice()));
    }

    #[test]
    fn durable_undo_revert_intent_lifecycle_and_paged_states() {
        let q = Queue::open_in_memory().unwrap();
        q.record_undo("j1", "main", &[serde_json::json!({"vault": "main", "path": "n.md"})]).unwrap();
        let entries = q.undo_for_job("j1").unwrap();
        let undo_id = entries[0].0;
        assert!(q.pending_reverts().unwrap().is_empty());

        q.begin_undo_revert(undo_id).unwrap();
        let pending = q.pending_reverts().unwrap();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].0, undo_id);
        assert_eq!(pending[0].1, "j1");
        assert_eq!(pending[0].2, "main");

        q.finish_undo_revert(undo_id).unwrap();
        assert!(q.pending_reverts().unwrap().is_empty());
        assert!(q.undo_for_job("j1").unwrap().is_empty());

        // list_states_paged
        for i in 0..5 {
            q.enqueue(JobKind::Ingest, src(&format!("pg{i}")), "p", None, 0, 1).unwrap();
        }
        let p1 = q.list_states_paged(&[JobState::Queued], 2, 0).unwrap();
        let p2 = q.list_states_paged(&[JobState::Queued], 2, 2).unwrap();
        let p3 = q.list_states_paged(&[JobState::Queued], 2, 4).unwrap();
        let p4 = q.list_states_paged(&[JobState::Queued], 2, 10).unwrap();
        assert_eq!((p1.len(), p2.len(), p3.len(), p4.len()), (2, 2, 1, 0));
        assert_ne!(p1[0].id, p2[0].id);
    }
}
