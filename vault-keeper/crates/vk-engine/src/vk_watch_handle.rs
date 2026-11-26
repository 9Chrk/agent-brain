//! Mode daemon : watchers + worker en tâche de fond. Arrêt = `drop` du handle.

use crate::thermal::sleep_unless_stopped;
use crate::Engine;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;
use vk_types::{SourceKind, VkResult};

pub struct Handle {
    stop: Arc<AtomicBool>,
    _watch: vk_watch::WatchHandle,
}

impl Drop for Handle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
    }
}

pub fn spawn(engine: Arc<Engine>) -> VkResult<Handle> {
    let profile = engine.profile();
    let watchers: Vec<_> = profile.watchers.iter().filter(|w| !w.paused && w.root().is_dir()).cloned().collect();
    let (tx, rx) = mpsc::channel::<vk_watch::WatchEvent>();
    let watch = vk_watch::start(&watchers, tx.clone())?;
    // Scan initial : fichiers déjà présents (dédupliqués par contenu).
    for w in &watchers {
        for p in vk_watch::initial_scan(w, 5000) {
            let _ = tx.send(vk_watch::WatchEvent { watcher_id: w.id.clone(), path: p });
        }
    }
    let stop = Arc::new(AtomicBool::new(false));
    let (e1, s1) = (engine.clone(), stop.clone());
    std::thread::spawn(move || {
        while !s1.load(Ordering::SeqCst) {
            if let Ok(ev) = rx.recv_timeout(Duration::from_millis(500)) {
                if let Err(err) = e1.submit_file(&ev.path, SourceKind::Watcher { id: ev.watcher_id.clone() }, None) {
                    e1.hub.log("warn", format!("{} : {err}", ev.path.display()));
                }
            }
        }
    });
    let (e2, s2) = (engine, stop.clone());
    std::thread::spawn(move || {
        while !s2.load(Ordering::SeqCst) {
            // Bridage thermique (Lot E1) : 0 = aucun job ; sinon pause entre deux jobs.
            let t = e2.thermal_throttle();
            if t.max_concurrent_jobs == 0 {
                sleep_unless_stopped(Duration::from_secs(1), &s2);
                continue;
            }
            let batch = if t.cooldown_ms > 0 { 1 } else { 50 };
            match e2.run_until_idle(batch) {
                Ok(0) | Err(_) => std::thread::sleep(Duration::from_millis(700)),
                Ok(_) if t.cooldown_ms > 0 => sleep_unless_stopped(Duration::from_millis(t.cooldown_ms), &s2),
                Ok(_) => {}
            }
        }
    });
    Ok(Handle { stop, _watch: watch })
}
