//! Mode daemon : watchers + worker en tâche de fond. Arrêt = `drop` du handle.
//! Les watchers peuvent être rechargés à chaud (`reload_watchers`) sans arrêter ni
//! bloquer sur le fil d'exécution des jobs en cours.

use crate::thermal::sleep_unless_stopped;
use crate::{Engine, WatchedBinding};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use vk_types::{VkError, VkResult};

const WATCH_QUEUE_CAPACITY: usize = 512;
const ERROR_RESCAN_BACKOFF: Duration = Duration::from_secs(2);

struct QueuedWatch {
    rig_stop: Arc<AtomicBool>,
    path: PathBuf,
    binding: WatchedBinding,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct WatcherSig {
    id: String,
    root: PathBuf,
    include: Vec<String>,
    exclude: Vec<String>,
    paused: bool,
    vault: String,
    pipeline: String,
    mirror: bool,
}

fn profile_watcher_sigs(profile: &vk_config::Profile) -> BTreeMap<String, WatcherSig> {
    profile
        .watchers
        .iter()
        .map(|w| {
            (
                w.id.clone(),
                WatcherSig {
                    id: w.id.clone(),
                    root: w.root(),
                    include: w.include.clone(),
                    exclude: w.exclude.clone(),
                    paused: w.paused,
                    vault: w.vault.clone(),
                    pipeline: w.pipeline.clone(),
                    mirror: w.mirror,
                },
            )
        })
        .collect()
}

struct WatcherRig {
    stop: Arc<AtomicBool>,
    _watch: vk_watch::WatchHandle,
    scan: Option<JoinHandle<()>>,
}

impl Drop for WatcherRig {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.scan.take() {
            if h.thread().id() != std::thread::current().id() {
                let _ = h.join();
            }
        }
    }
}

pub struct Handle {
    engine: Arc<Engine>,
    stop: Arc<AtomicBool>,
    tx: mpsc::SyncSender<QueuedWatch>,
    rig: Option<WatcherRig>,
    workers: Vec<JoinHandle<()>>,
    _daemon_lock: Option<vk_vault::FileLock>,
    active_watchers: BTreeSet<(String, PathBuf)>,
    watcher_sigs: BTreeMap<String, WatcherSig>,
}

impl Handle {
    /// Couple `(id, chemin)` des watchers actifs dans cette instance (évite les rescans inutiles).
    pub fn active_watchers(&self) -> &BTreeSet<(String, PathBuf)> {
        &self.active_watchers
    }

    /// Recharge uniquement les watchers modifiés à chaud selon le profil courant, sans interrompre
    /// le worker ni rescanner les watchers inchangés (VK-04 / VK-23).
    pub fn reload_watchers(&mut self) -> VkResult<()> {
        let new_sigs = profile_watcher_sigs(&self.engine.profile());
        if new_sigs == self.watcher_sigs {
            return Ok(());
        }
        let unchanged_ids: BTreeSet<String> =
            new_sigs.iter().filter(|(id, sig)| !sig.paused && self.watcher_sigs.get(*id) == Some(*sig)).map(|(id, _)| id.clone()).collect();
        let (rig, active, sigs) = start_rig(&self.engine, &self.tx, &unchanged_ids);
        self.rig = Some(rig);
        self.active_watchers = active;
        self.watcher_sigs = sigs;
        Ok(())
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        self.rig = None;
        let current = std::thread::current().id();
        for h in self.workers.drain(..) {
            if h.thread().id() != current {
                let _ = h.join();
            }
        }
        self._daemon_lock = None;
    }
}

fn start_rig(
    engine: &Arc<Engine>,
    tx: &mpsc::SyncSender<QueuedWatch>,
    skip_scan_ids: &BTreeSet<String>,
) -> (WatcherRig, BTreeSet<(String, PathBuf)>, BTreeMap<String, WatcherSig>) {
    let profile = engine.profile();
    let profile_rev = engine.profile_rev();
    let sigs = profile_watcher_sigs(&profile);
    let active_cfgs: Vec<_> = profile.watchers.iter().filter(|w| !w.paused).cloned().collect();
    let bindings: Arc<BTreeMap<String, WatchedBinding>> = Arc::new(
        active_cfgs
            .iter()
            .map(|w| {
                (
                    w.id.clone(),
                    WatchedBinding {
                        watcher_id: w.id.clone(),
                        root: w.root(),
                        vault: w.vault.clone(),
                        pipeline: w.pipeline.clone(),
                        mirror: w.mirror,
                        profile_rev,
                    },
                )
            })
            .collect(),
    );
    let rstop = Arc::new(AtomicBool::new(false));
    let overflow = Arc::new(AtomicBool::new(false));
    let rescan_err = Arc::new(AtomicBool::new(false));

    let (tx_live, s_live, overflow_live, bindings_live) = (tx.clone(), rstop.clone(), overflow.clone(), bindings.clone());
    let (e_err, s_err, rescan_err_cb) = (engine.clone(), rstop.clone(), rescan_err.clone());
    let (watch, partial_errors) = vk_watch::start_with_handler_partial(
        &active_cfgs,
        move |ev| {
            if s_live.load(Ordering::SeqCst) {
                return;
            }
            let Some(binding) = bindings_live.get(&ev.watcher_id).cloned() else {
                return;
            };
            let item = QueuedWatch { rig_stop: s_live.clone(), path: ev.path, binding };
            if matches!(tx_live.try_send(item), Err(mpsc::TrySendError::Full(_))) {
                overflow_live.store(true, Ordering::SeqCst);
            }
        },
        move |wid, err| {
            if s_err.load(Ordering::SeqCst) {
                return;
            }
            let msg = err.to_string();
            e_err.record_watcher_error(&wid, msg.clone());
            e_err.hub.log("warn", msg);
            rescan_err_cb.store(true, Ordering::SeqCst);
        },
    );

    let mut initial_errors = BTreeMap::new();
    let mut failed_ids = BTreeSet::new();
    for (wid, err) in partial_errors {
        let msg = err.to_string();
        engine.hub.log("warn", msg.clone());
        failed_ids.insert(wid.clone());
        initial_errors.insert(wid, msg);
    }
    engine.set_watcher_errors(initial_errors);

    let healthy_watchers: Vec<_> = active_cfgs.into_iter().filter(|w| !failed_ids.contains(&w.id)).collect();
    let active_watchers: BTreeSet<(String, PathBuf)> = healthy_watchers.iter().map(|w| (w.id.clone(), w.root())).collect();

    let (tx_scan, s_scan, e_scan, bindings_scan) = (tx.clone(), rstop.clone(), engine.clone(), bindings);
    let mut skip_ids = skip_scan_ids.clone();
    let scan = std::thread::spawn(move || loop {
        for w in &healthy_watchers {
            if skip_ids.contains(&w.id) {
                continue;
            }
            let Some(binding) = bindings_scan.get(&w.id).cloned() else {
                continue;
            };
            let mut queued = 0usize;
            let report = vk_watch::visit_existing_reported(
                w,
                || s_scan.load(Ordering::SeqCst),
                |path| {
                    let mut item = QueuedWatch { rig_stop: s_scan.clone(), path, binding: binding.clone() };
                    while !s_scan.load(Ordering::SeqCst) {
                        match tx_scan.try_send(item) {
                            Ok(()) => {
                                queued += 1;
                                return true;
                            }
                            Err(mpsc::TrySendError::Full(retry)) => {
                                item = retry;
                                sleep_unless_stopped(Duration::from_millis(20), &s_scan);
                            }
                            Err(mpsc::TrySendError::Disconnected(_)) => return false,
                        }
                    }
                    false
                },
            );
            if s_scan.load(Ordering::SeqCst) {
                return;
            }
            if !report.skipped_dirs.is_empty() || !report.skipped_entries.is_empty() {
                let sample = report.skipped_dirs.first().or_else(|| report.skipped_entries.first()).cloned().unwrap_or_default();
                let msg = format!(
                    "watcher {} : scan partiel ({} dossier(s), {} entrée(s) ignorés ; ex. {sample})",
                    w.id,
                    report.skipped_dirs.len(),
                    report.skipped_entries.len()
                );
                e_scan.record_watcher_error(&w.id, msg.clone());
                e_scan.hub.log("warn", msg);
            } else {
                e_scan.clear_watcher_error(&w.id);
            }
            e_scan.hub.log("info", format!("watcher {} : {queued} fichier(s) transmis au contrôle d'ingestion", w.id));
        }
        skip_ids.clear();
        loop {
            if s_scan.load(Ordering::SeqCst) {
                return;
            }
            if overflow.swap(false, Ordering::SeqCst) {
                e_scan.hub.log("warn", "file des watchers saturée : nouveau scan des dossiers");
                break;
            }
            if rescan_err.swap(false, Ordering::SeqCst) {
                e_scan.hub.log("warn", "erreur du backend de surveillance : nouveau scan de rattrapage après délai");
                sleep_unless_stopped(ERROR_RESCAN_BACKOFF, &s_scan);
                if s_scan.load(Ordering::SeqCst) {
                    return;
                }
                break;
            }
            sleep_unless_stopped(Duration::from_millis(200), &s_scan);
        }
    });
    (WatcherRig { stop: rstop, _watch: watch, scan: Some(scan) }, active_watchers, sigs)
}

pub fn spawn(engine: Arc<Engine>) -> VkResult<Handle> {
    spawn_with_known(engine, None)
}

/// Relance le démon en ne scannant initialement que les watchers absents de `known`.
pub fn spawn_incremental(engine: Arc<Engine>, known: &BTreeSet<(String, PathBuf)>) -> VkResult<Handle> {
    spawn_with_known(engine, Some(known))
}

fn spawn_with_known(engine: Arc<Engine>, known: Option<&BTreeSet<(String, PathBuf)>>) -> VkResult<Handle> {
    let lock_path = engine.lock_dir.join("daemon.lock");
    let Some(daemon_lock) = vk_vault::try_lock_exclusive(&lock_path)? else {
        return Err(VkError::Other("un autre démon Vault Keeper est déjà actif sur ce profil".into()));
    };
    // VK-74 : reprise immédiate une fois `daemon.lock` détenu par cette instance.
    if engine.recover_abandoned_jobs_inner(true).unwrap_or(false) {
        engine.recovery_needed.store(false, Ordering::Release);
    }
    let skip_scan_ids: BTreeSet<String> = match known {
        Some(k) => {
            engine.profile().watchers.iter().filter(|w| !w.paused && k.contains(&(w.id.clone(), w.root()))).map(|w| w.id.clone()).collect()
        }
        None => BTreeSet::new(),
    };
    let (tx, rx) = mpsc::sync_channel::<QueuedWatch>(WATCH_QUEUE_CAPACITY);
    let (rig, active_watchers, watcher_sigs) = start_rig(&engine, &tx, &skip_scan_ids);
    let stop = Arc::new(AtomicBool::new(false));
    let (e1, s1) = (engine.clone(), stop.clone());
    let w_ingest = std::thread::spawn(move || {
        while !s1.load(Ordering::SeqCst) {
            if let Ok(ev) = rx.recv_timeout(Duration::from_millis(250)) {
                if ev.rig_stop.load(Ordering::SeqCst) {
                    continue;
                }
                if let Err(err) = e1.submit_watched_file(&ev.path, &ev.binding, &ev.rig_stop) {
                    e1.hub.log("warn", format!("{} : {err}", ev.path.display()));
                }
            }
        }
    });
    let (e2, s2) = (engine.clone(), stop.clone());
    let w_run = std::thread::spawn(move || {
        let mut last_maint = Instant::now();
        let maint_every = Duration::from_secs(600);
        while !s2.load(Ordering::SeqCst) {
            // VK-74 : si la reprise a été différée (ex. CLI concurrente sur `jobs.lock`), réessayer avant de réclamer.
            if e2.recovery_needed.load(Ordering::Acquire) && e2.active_count() == 0 {
                match e2.recover_abandoned_jobs_inner(true) {
                    Ok(true) => e2.recovery_needed.store(false, Ordering::Release),
                    Ok(false) => {}
                    Err(err) => e2.record_worker_error(&err.to_string()),
                }
            }
            // Bridage thermique (Lot E1) : 0 = aucun job ; sinon pause entre deux jobs.
            let t = e2.thermal_throttle();
            if t.max_concurrent_jobs == 0 {
                sleep_unless_stopped(Duration::from_secs(1), &s2);
                continue;
            }
            let batch = if t.cooldown_ms > 0 { 1 } else { 50 };
            match e2.run_until_idle_unless(batch, &s2) {
                Err(err) => {
                    e2.record_worker_error(&err.to_string());
                    sleep_unless_stopped(Duration::from_millis(500), &s2);
                }
                Ok(n) => {
                    if e2.record_worker_ok() && e2.active_count() == 0 && e2.recover_abandoned_jobs_inner(true).unwrap_or(false) {
                        e2.recovery_needed.store(false, Ordering::Release);
                    }
                    if n == 0 {
                        // Réindexation incrémentale à froid + compaction SQLite (toutes les 10 min) (VK-06).
                        if last_maint.elapsed() >= maint_every {
                            last_maint = Instant::now();
                            let _ = e2.reindex(None);
                            let _ = e2.queue.incremental_vacuum(64);
                        }
                        sleep_unless_stopped(Duration::from_millis(500), &s2);
                    } else if t.cooldown_ms > 0 {
                        sleep_unless_stopped(Duration::from_millis(t.cooldown_ms), &s2);
                    }
                }
            }
        }
    });
    // Voie coopérative n° 2 : active uniquement quand `Throttle.max_concurrent_jobs >= 2`,
    // pour éviter qu'un long OCR/LLM ne bloque l'ingestion rapide de notes Markdown.
    let (e3, s3) = (engine.clone(), stop.clone());
    let w_run_2 = std::thread::spawn(move || {
        while !s3.load(Ordering::SeqCst) {
            let t = e3.thermal_throttle();
            if t.max_concurrent_jobs < 2 {
                sleep_unless_stopped(Duration::from_secs(1), &s3);
                continue;
            }
            match e3.run_until_idle_unless(10, &s3) {
                Err(err) => {
                    e3.record_worker_error(&err.to_string());
                    sleep_unless_stopped(Duration::from_millis(650), &s3);
                }
                Ok(n) => {
                    if e3.record_worker_ok() && e3.active_count() == 0 && e3.recover_abandoned_jobs_inner(true).unwrap_or(false) {
                        e3.recovery_needed.store(false, Ordering::Release);
                    }
                    if n == 0 {
                        sleep_unless_stopped(Duration::from_millis(650), &s3);
                    } else if t.cooldown_ms > 0 {
                        sleep_unless_stopped(Duration::from_millis(t.cooldown_ms), &s3);
                    }
                }
            }
        }
    });
    // La sauvegarde locale tourne aussi lorsque la file ne se vide pas. Le push
    // reste réservé à `vk backup` avec `git_push` explicitement activé.
    let (e4, s4) = (engine.clone(), stop.clone());
    let w_backup = std::thread::spawn(move || {
        while !s4.load(Ordering::SeqCst) {
            sleep_unless_stopped(Duration::from_secs(600), &s4);
            if s4.load(Ordering::SeqCst) {
                break;
            }
            match e4.backup(None, false) {
                Ok(reports) => {
                    for report in reports.into_iter().filter(|r| r.error.is_none()) {
                        if report.skipped_no_repo {
                            e4.hub.log("warn", format!("sauvegarde locale {} : dépôt Git absent", report.vault));
                        } else {
                            e4.hub.log("info", format!("sauvegarde locale {} : vérifiée ({} fichier(s))", report.vault, report.files));
                        }
                    }
                }
                Err(err) => e4.hub.log("warn", format!("sauvegarde locale : {err}")),
            }
        }
    });
    Ok(Handle {
        engine,
        stop,
        tx,
        rig: Some(rig),
        workers: vec![w_ingest, w_run, w_run_2, w_backup],
        _daemon_lock: Some(daemon_lock),
        active_watchers,
        watcher_sigs,
    })
}
