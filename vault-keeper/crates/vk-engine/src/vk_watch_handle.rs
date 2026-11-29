//! Mode daemon : watchers + worker en tâche de fond. Arrêt = `drop` du handle.
//! Les watchers peuvent être rechargés à chaud (`reload_watchers`) sans arrêter ni
//! bloquer sur le fil d'exécution des jobs en cours.

use crate::thermal::sleep_unless_stopped;
use crate::Engine;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use vk_types::{SourceKind, VkError, VkResult};

const WATCH_QUEUE_CAPACITY: usize = 512;
type QueuedWatch = (Arc<AtomicBool>, vk_watch::WatchEvent);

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
}

impl Handle {
    /// Couple `(id, chemin)` des watchers actifs dans cette instance (évite les rescans inutiles).
    pub fn active_watchers(&self) -> &BTreeSet<(String, PathBuf)> {
        &self.active_watchers
    }

    /// Recharge uniquement les watchers à chaud selon le profil courant, sans interrompre le worker
    /// ni bloquer l'appelant sur un job LLM/OCR en vol.
    pub fn reload_watchers(&mut self) -> VkResult<()> {
        // Les filtres peuvent changer à id et chemin constants. Refaire le scan,
        // et conserver l'ancien rig si le nouveau ne peut pas démarrer.
        let (rig, active) = start_rig(&self.engine, &self.tx, None)?;
        self.rig = Some(rig);
        self.active_watchers = active;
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
    known: Option<&BTreeSet<(String, PathBuf)>>,
) -> VkResult<(WatcherRig, BTreeSet<(String, PathBuf)>)> {
    let profile = engine.profile();
    for w in profile.watchers.iter().filter(|w| !w.paused && !w.root().is_dir()) {
        engine.hub.log("warn", format!("watcher {} : dossier indisponible", w.id));
    }
    let watchers: Vec<_> = profile.watchers.iter().filter(|w| !w.paused && w.root().is_dir()).cloned().collect();
    let active_watchers: BTreeSet<(String, PathBuf)> = watchers.iter().map(|w| (w.id.clone(), w.root())).collect();
    let rstop = Arc::new(AtomicBool::new(false));
    let overflow = Arc::new(AtomicBool::new(false));
    let (tx_live, s_live, overflow_live) = (tx.clone(), rstop.clone(), overflow.clone());
    let watch = vk_watch::start_with_handler(&watchers, move |ev| {
        if !s_live.load(Ordering::SeqCst) && matches!(tx_live.try_send((s_live.clone(), ev)), Err(mpsc::TrySendError::Full(_))) {
            overflow_live.store(true, Ordering::SeqCst);
        }
    })
    .inspect_err(|_| rstop.store(true, Ordering::SeqCst))?;
    let (tx_scan, s_scan, e_scan) = (tx.clone(), rstop.clone(), engine.clone());
    let mut known = known.cloned();
    let scan = std::thread::spawn(move || loop {
        for w in &watchers {
            if known.as_ref().is_some_and(|k| k.contains(&(w.id.clone(), w.root()))) {
                continue;
            }
            let mut queued = 0;
            vk_watch::visit_existing(
                w,
                || s_scan.load(Ordering::SeqCst),
                |path| {
                    let mut item = (s_scan.clone(), vk_watch::WatchEvent { watcher_id: w.id.clone(), path });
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
            e_scan.hub.log("info", format!("watcher {} : {queued} fichier(s) transmis au contrôle d'ingestion", w.id));
        }
        known = None;
        while !overflow.swap(false, Ordering::SeqCst) {
            if s_scan.load(Ordering::SeqCst) {
                return;
            }
            sleep_unless_stopped(Duration::from_millis(200), &s_scan);
        }
        e_scan.hub.log("warn", "file des watchers saturée : nouveau scan des dossiers");
    });
    Ok((WatcherRig { stop: rstop, _watch: watch, scan: Some(scan) }, active_watchers))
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
    let (tx, rx) = mpsc::sync_channel::<QueuedWatch>(WATCH_QUEUE_CAPACITY);
    let (rig, active_watchers) = start_rig(&engine, &tx, known)?;
    let stop = Arc::new(AtomicBool::new(false));
    let (e1, s1) = (engine.clone(), stop.clone());
    let w_ingest = std::thread::spawn(move || {
        while !s1.load(Ordering::SeqCst) {
            if let Ok((rig_stop, ev)) = rx.recv_timeout(Duration::from_millis(250)) {
                if rig_stop.load(Ordering::SeqCst) {
                    continue;
                }
                if let Err(err) = e1.submit_file(&ev.path, SourceKind::Watcher { id: ev.watcher_id.clone() }, None) {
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
            // Bridage thermique (Lot E1) : 0 = aucun job ; sinon pause entre deux jobs.
            let t = e2.thermal_throttle();
            if t.max_concurrent_jobs == 0 {
                sleep_unless_stopped(Duration::from_secs(1), &s2);
                continue;
            }
            let batch = if t.cooldown_ms > 0 { 1 } else { 50 };
            match e2.run_until_idle_unless(batch, &s2) {
                Ok(0) | Err(_) => {
                    // Réindexation incrémentale à froid (toutes les 10 min).
                    if last_maint.elapsed() >= maint_every {
                        last_maint = Instant::now();
                        let _ = e2.reindex(None);
                    }
                    sleep_unless_stopped(Duration::from_millis(500), &s2);
                }
                Ok(_) if t.cooldown_ms > 0 => sleep_unless_stopped(Duration::from_millis(t.cooldown_ms), &s2),
                Ok(_) => {}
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
                Ok(0) | Err(_) => sleep_unless_stopped(Duration::from_millis(650), &s3),
                Ok(_) if t.cooldown_ms > 0 => sleep_unless_stopped(Duration::from_millis(t.cooldown_ms), &s3),
                Ok(_) => {}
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
    })
}
