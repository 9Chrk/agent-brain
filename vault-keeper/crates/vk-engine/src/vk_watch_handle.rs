//! Mode daemon : watchers + worker en tâche de fond. Arrêt = `drop` du handle.
//! Les watchers peuvent être rechargés à chaud (`reload_watchers`) sans arrêter ni
//! bloquer sur le fil d'exécution des jobs en cours.

use crate::thermal::sleep_unless_stopped;
use crate::Engine;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use vk_types::{SourceKind, VkError, VkResult};

enum QueuedWatch {
    Initial(vk_watch::WatchEvent),
    Live(vk_watch::WatchEvent),
}

struct WatcherRig {
    stop: Arc<AtomicBool>,
    _watch: vk_watch::WatchHandle,
    fwd: Option<JoinHandle<()>>,
}

impl Drop for WatcherRig {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.fwd.take() {
            if h.thread().id() != std::thread::current().id() {
                let _ = h.join();
            }
        }
    }
}

pub struct Handle {
    engine: Arc<Engine>,
    stop: Arc<AtomicBool>,
    tx: mpsc::Sender<QueuedWatch>,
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
        let prev = self.active_watchers.clone();
        self.rig = None; // coupe uniquement l'ancien WatcherRig (≤ 250 ms)
        let (rig, active) = start_rig(&self.engine, &self.tx, Some(&prev))?;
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

/// Attend brièvement que la taille / date de modification d'un fichier créé à chaud se stabilise
/// (téléchargement ou copie lente). `false` si le fichier disparaît ou si l'arrêt est demandé.
fn wait_until_stable(path: &Path, stop: &AtomicBool) -> bool {
    let snap = |p: &Path| std::fs::metadata(p).ok().map(|m| (m.len(), m.modified().ok()));
    let Some(mut prev) = snap(path) else { return false };
    for _ in 0..4 {
        sleep_unless_stopped(Duration::from_millis(100), stop);
        if stop.load(Ordering::SeqCst) {
            return false;
        }
        let Some(cur) = snap(path) else { return false };
        if cur == prev {
            return true;
        }
        prev = cur;
    }
    true
}

fn start_rig(
    engine: &Engine,
    tx: &mpsc::Sender<QueuedWatch>,
    known: Option<&BTreeSet<(String, PathBuf)>>,
) -> VkResult<(WatcherRig, BTreeSet<(String, PathBuf)>)> {
    let profile = engine.profile();
    let watchers: Vec<_> = profile.watchers.iter().filter(|w| !w.paused && w.root().is_dir()).cloned().collect();
    let active_watchers: BTreeSet<(String, PathBuf)> = watchers.iter().map(|w| (w.id.clone(), w.root())).collect();
    let (live_tx, live_rx) = mpsc::channel::<vk_watch::WatchEvent>();
    let watch = vk_watch::start(&watchers, live_tx)?;
    for w in &watchers {
        let key = (w.id.clone(), w.root());
        if known.is_some_and(|k| k.contains(&key)) {
            continue;
        }
        for p in vk_watch::initial_scan(w, 5000) {
            let _ = tx.send(QueuedWatch::Initial(vk_watch::WatchEvent { watcher_id: w.id.clone(), path: p }));
        }
    }
    let rstop = Arc::new(AtomicBool::new(false));
    let (tx_fwd, s_fwd) = (tx.clone(), rstop.clone());
    let fwd = std::thread::spawn(move || {
        while !s_fwd.load(Ordering::SeqCst) {
            if let Ok(ev) = live_rx.recv_timeout(Duration::from_millis(200)) {
                let _ = tx_fwd.send(QueuedWatch::Live(ev));
            }
        }
    });
    Ok((WatcherRig { stop: rstop, _watch: watch, fwd: Some(fwd) }, active_watchers))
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
    let (tx, rx) = mpsc::channel::<QueuedWatch>();
    let (rig, active_watchers) = start_rig(&engine, &tx, known)?;
    let stop = Arc::new(AtomicBool::new(false));
    let (e1, s1) = (engine.clone(), stop.clone());
    let w_ingest = std::thread::spawn(move || {
        while !s1.load(Ordering::SeqCst) {
            if let Ok(item) = rx.recv_timeout(Duration::from_millis(250)) {
                let (ev, is_live) = match item {
                    QueuedWatch::Initial(ev) => (ev, false),
                    QueuedWatch::Live(ev) => (ev, true),
                };
                if is_live && !wait_until_stable(&ev.path, &s1) {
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
                    // Maintenance de fond à froid (toutes les 10 min) : réindexation incrémentale
                    // et sauvegarde Git locale pour les coffres ayant `git_snapshot = true`.
                    if last_maint.elapsed() >= maint_every {
                        last_maint = Instant::now();
                        let _ = e2.reindex(None);
                        if e2.profile().vaults.iter().any(|v| v.git_snapshot) {
                            let _ = e2.backup(None, false);
                        }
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
    Ok(Handle {
        engine,
        stop,
        tx,
        rig: Some(rig),
        workers: vec![w_ingest, w_run, w_run_2],
        _daemon_lock: Some(daemon_lock),
        active_watchers,
    })
}
