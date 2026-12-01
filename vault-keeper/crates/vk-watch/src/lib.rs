//! Surveillance de dossiers (FSEvents / ReadDirectoryChanges / inotify via
//! `notify`) avec debounce et filtres glob du profil.
//!
//! Ne lit ni n'écrit aucun fichier : émet des [`WatchEvent`] que l'orchestrateur
//! transforme en jobs. Les fichiers cachés, temporaires et en cours d'écriture
//! (taille instable) sont ignorés.

use notify_debouncer_mini::{new_debouncer, notify::RecursiveMode, DebounceEventResult, DebouncedEventKind, Debouncer};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::time::Duration;
use vk_config::WatcherCfg;
use vk_types::{VkError, VkResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchEvent {
    pub watcher_id: String,
    pub path: PathBuf,
}

/// `canonicalize` sans préfixe verbatim Windows (voir `vk_vault::canonicalize`).
fn vk_canon(p: &Path) -> std::io::Result<PathBuf> {
    let c = std::fs::canonicalize(p)?;
    #[cfg(windows)]
    {
        let s = c.to_string_lossy();
        if let Some(rest) = s.strip_prefix(r"\\?\") {
            if rest.as_bytes().get(1) == Some(&b':') {
                return Ok(PathBuf::from(rest));
            }
        }
    }
    Ok(c)
}

/// Fichier à ignorer quel que soit le filtre (temporaires d'éditeurs, synchro…).
/// `path` est **relatif à la racine du watcher** (la racine elle-même peut être cachée).
pub fn is_noise(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    name.starts_with('.')
        || name.starts_with("~$")
        || name.ends_with('~')
        || [".tmp", ".part", ".crdownload", ".download", ".swp", ".icloud"].iter().any(|s| name.ends_with(s))
        || path.components().any(|c| c.as_os_str().to_str().map(|s| s.starts_with('.') && s.len() > 1).unwrap_or(false))
}

fn accepts_compiled(matcher: &vk_config::CompiledWatcherMatcher, root: &Path, path: &Path) -> bool {
    let Ok(relp) = path.strip_prefix(root) else { return false };
    if is_noise(relp) || !path.is_file() {
        return false;
    }
    matcher.matches(&relp.to_string_lossy().replace('\\', "/"))
}

/// Le fichier passe-t-il les filtres du watcher ?
pub fn accepts(cfg: &WatcherCfg, root: &Path, path: &Path) -> bool {
    accepts_compiled(&cfg.compile_matcher(), root, path)
}

/// Dossier du fichier relatif à la racine du watcher, séparateur `/` (mode `mirror`) :
/// `<racine>/BA1/INFO/F101 Prog/cours.pdf` → `BA1/INFO/F101 Prog`. `None` si le fichier est
/// hors de la racine ; chaîne vide s'il est à la racine. Tolère racine / chemin non canoniques.
pub fn mirror_dir(cfg: &WatcherCfg, path: &Path) -> Option<String> {
    let root = cfg.root();
    let rel = match path.strip_prefix(&root) {
        Ok(r) => r.to_path_buf(),
        Err(_) => {
            let (r, p) = (vk_canon(&root).ok()?, vk_canon(path).ok()?);
            p.strip_prefix(&r).ok()?.to_path_buf()
        }
    };
    let dir = rel.parent()?;
    let parts: Vec<String> = dir
        .components()
        .map(|c| match c {
            std::path::Component::Normal(n) => n.to_str().map(String::from),
            _ => None,
        })
        .collect::<Option<_>>()?;
    Some(parts.join("/"))
}

/// Fichiers déjà présents (scan initial au démarrage d'un watcher).
pub fn initial_scan(cfg: &WatcherCfg, max: usize) -> Vec<PathBuf> {
    let mut out = vec![];
    if max > 0 {
        visit_existing(
            cfg,
            || false,
            |path| {
                out.push(path);
                out.len() < max
            },
        );
    }
    out.sort();
    out
}

/// Rapport de scan initial : fichiers visités et erreurs rencontrées sans interrompre le parcours.
#[derive(Debug, Clone, Default)]
pub struct ScanReport {
    pub visited: usize,
    pub skipped_dirs: Vec<String>,
    pub skipped_entries: Vec<String>,
}

/// Parcourt sans matérialiser tous les chemins. `visit` renvoie `false` pour interrompre le scan.
pub fn visit_existing(cfg: &WatcherCfg, stopped: impl Fn() -> bool, visit: impl FnMut(PathBuf) -> bool) {
    let _ = visit_existing_reported(cfg, stopped, visit);
}

/// Comme [`visit_existing`], en enregistrant chaque erreur (`read_dir`, lecture d'entrée, `file_type`).
pub fn visit_existing_reported(cfg: &WatcherCfg, stopped: impl Fn() -> bool, mut visit: impl FnMut(PathBuf) -> bool) -> ScanReport {
    let mut report = ScanReport::default();
    let root = cfg.root();
    let matcher = cfg.compile_matcher();
    let mut stack = vec![root.clone()];
    while let Some(d) = stack.pop() {
        if stopped() {
            return report;
        }
        let rd = match std::fs::read_dir(&d) {
            Ok(rd) => rd,
            Err(err) => {
                report.skipped_dirs.push(format!("{}: {err}", d.display()));
                continue;
            }
        };
        for entry_res in rd {
            if stopped() {
                return report;
            }
            let e = match entry_res {
                Ok(e) => e,
                Err(err) => {
                    report.skipped_entries.push(format!("{}: {err}", d.display()));
                    continue;
                }
            };
            let p = e.path();
            let ft = match e.file_type() {
                Ok(ft) => ft,
                Err(err) => {
                    report.skipped_entries.push(format!("{}: {err}", p.display()));
                    continue;
                }
            };
            if ft.is_symlink() || is_noise(p.strip_prefix(&root).unwrap_or(&p)) {
                continue;
            }
            if ft.is_dir() {
                stack.push(p);
            } else if accepts_compiled(&matcher, &root, &p) {
                report.visited += 1;
                if !visit(p) {
                    return report;
                }
            }
        }
    }
    report
}

/// Garde vivant(s) le(s) watcher(s) ; les arrêter = le `drop`.
pub struct WatchHandle {
    _debouncers: Vec<Debouncer<notify_debouncer_mini::notify::RecommendedWatcher>>,
}

/// Démarre un watcher par config non en pause. Debounce de 1,5 s : un fichier
/// en cours de copie n'est remonté qu'une fois stable.
pub fn start(cfgs: &[WatcherCfg], tx: Sender<WatchEvent>) -> VkResult<WatchHandle> {
    start_with_handler(cfgs, move |ev| {
        let _ = tx.send(ev);
    })
}

/// Variante permettant à l'appelant de borner sa file d'événements.
pub fn start_with_handler(cfgs: &[WatcherCfg], on_event: impl Fn(WatchEvent) + Clone + Send + 'static) -> VkResult<WatchHandle> {
    let (handle, errors) = start_with_handler_partial(cfgs, on_event, |_, _| {});
    if let Some((_, err)) = errors.into_iter().next() {
        return Err(err);
    }
    Ok(handle)
}

/// Démarre tous les watchers sains même si certains échouent, renvoie les erreurs de démarrage
/// attribuées par `watcher_id` et transmet les erreurs asynchrones du backend `notify` à `on_error`.
pub fn start_with_handler_partial<F, E>(watchers: &[WatcherCfg], on_event: F, on_error: E) -> (WatchHandle, Vec<(String, VkError)>)
where
    F: Fn(WatchEvent) + Clone + Send + 'static,
    E: Fn(String, VkError) + Clone + Send + 'static,
{
    let mut ds = vec![];
    let mut errors = vec![];
    for cfg in watchers.iter().filter(|c| !c.paused) {
        // Racine canonique : FSEvents rapporte des chemins résolus (/private/var/… sur macOS).
        let root = match vk_canon(&cfg.root()) {
            Ok(root) => root,
            Err(_) => {
                errors.push((cfg.id.clone(), VkError::Config(format!("watcher {} : {} introuvable", cfg.id, cfg.root().display()))));
                continue;
            }
        };
        if !root.is_dir() {
            errors.push((cfg.id.clone(), VkError::Config(format!("watcher {} : {} n'est pas un dossier", cfg.id, root.display()))));
            continue;
        }
        let matcher = cfg.compile_matcher();
        let (id, r, notify, report_err) = (cfg.id.clone(), root.clone(), on_event.clone(), on_error.clone());
        let mut deb = match new_debouncer(Duration::from_millis(1500), move |res: DebounceEventResult| match res {
            Ok(events) => {
                for ev in events {
                    if ev.kind == DebouncedEventKind::AnyContinuous {
                        continue; // attendre l'événement final après stabilisation
                    }
                    let p = vk_canon(&ev.path).unwrap_or(ev.path);
                    if accepts_compiled(&matcher, &r, &p) {
                        notify(WatchEvent { watcher_id: id.clone(), path: p });
                    }
                }
            }
            Err(err) => {
                report_err(id.clone(), VkError::Other(format!("watcher {id} : {err}")));
            }
        }) {
            Ok(deb) => deb,
            Err(e) => {
                errors.push((cfg.id.clone(), VkError::Other(format!("watcher {} : {e}", cfg.id))));
                continue;
            }
        };
        if let Err(e) = deb.watcher().watch(&root, RecursiveMode::Recursive) {
            errors.push((cfg.id.clone(), VkError::Other(format!("watcher {} : {e}", cfg.id))));
            continue;
        }
        ds.push(deb);
    }
    (WatchHandle { _debouncers: ds }, errors)
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod tests {
    use super::*;

    fn cfg(path: &Path) -> WatcherCfg {
        WatcherCfg {
            id: "w".into(),
            path: path.display().to_string(),
            vault: "main".into(),
            pipeline: "ingest-default".into(),
            policy: None,
            sensitivity: None,
            folder: None,
            write_action: None,
            include: vec!["*.md".into(), "*.pdf".into()],
            exclude: vec!["brouillon*".into()],
            paused: false,
            mirror: false,
        }
    }

    #[test]
    fn mirror_dir_relatif() {
        let d = tempfile::tempdir().unwrap();
        let sub = d.path().join("BA1").join("INFO").join("F101 Prog");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::write(sub.join("cours.pdf"), "x").unwrap();
        std::fs::write(d.path().join("racine.md"), "x").unwrap();
        let c = cfg(d.path());
        assert_eq!(mirror_dir(&c, &sub.join("cours.pdf")).as_deref(), Some("BA1/INFO/F101 Prog"));
        assert_eq!(mirror_dir(&c, &d.path().join("racine.md")).as_deref(), Some(""));
        let autre = tempfile::tempdir().unwrap();
        std::fs::write(autre.path().join("x.md"), "x").unwrap();
        assert_eq!(mirror_dir(&c, &autre.path().join("x.md")), None);
    }

    #[test]
    fn noise_filter() {
        for n in [".DS_Store", "~$doc.docx", "a.md.tmp", "x.part", "f.crdownload", ".obsidian/x.md"] {
            assert!(is_noise(Path::new(n)), "{n}");
        }
        assert!(!is_noise(Path::new("cours/a.md")));
    }

    #[test]
    fn initial_scan_respects_globs() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("sub")).unwrap();
        for f in ["a.md", "sub/b.pdf", "c.docx", "brouillon.md", ".cache.md"] {
            std::fs::write(d.path().join(f), "x").unwrap();
        }
        let got: Vec<String> = initial_scan(&cfg(d.path()), 100)
            .iter()
            .map(|p| p.strip_prefix(d.path()).unwrap().to_string_lossy().replace('\\', "/"))
            .collect();
        assert_eq!(got, vec!["a.md", "sub/b.pdf"]);
    }

    #[test]
    fn visit_existing_can_be_cancelled_without_materializing_the_scan() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("first.md"), "x").unwrap();
        std::fs::write(dir.path().join("second.md"), "x").unwrap();
        let cfg = cfg(dir.path());
        let mut visited = 0;
        visit_existing(
            &cfg,
            || false,
            |_| {
                visited += 1;
                false
            },
        );
        assert_eq!(visited, 1);
        visit_existing(&cfg, || true, |_| panic!("le parcours est déjà terminé"));
    }

    #[cfg(unix)]
    #[test]
    fn visit_existing_reported_records_unreadable_subdir() {
        use std::os::unix::fs::PermissionsExt;

        struct RestorePerm(PathBuf);
        impl Drop for RestorePerm {
            fn drop(&mut self) {
                let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
            }
        }

        let dir = tempfile::tempdir().unwrap();
        let readable = dir.path().join("ok.md");
        let locked = dir.path().join("locked");
        std::fs::write(&readable, "x").unwrap();
        std::fs::create_dir_all(&locked).unwrap();
        std::fs::write(locked.join("hidden.md"), "x").unwrap();

        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
        let _guard = RestorePerm(locked.clone());

        let mut seen = vec![];
        let report = visit_existing_reported(
            &cfg(dir.path()),
            || false,
            |p| {
                seen.push(p);
                true
            },
        );

        assert_eq!(report.visited, 1);
        assert_eq!(seen.len(), 1);
        assert!(!report.skipped_dirs.is_empty(), "attendu au moins un dossier ignoré : {report:?}");
        assert!(report.skipped_dirs.iter().any(|s| s.contains("locked")), "{:?}", report.skipped_dirs);
    }

    #[test]
    fn start_with_handler_partial_starts_healthy_watcher_and_reports_bad_one() {
        let good_dir = tempfile::tempdir().unwrap();
        let missing = good_dir.path().join("n-existe-pas");

        let mut bad_cfg = cfg(&missing);
        bad_cfg.id = "bad-watcher".into();
        let mut good_cfg = cfg(good_dir.path());
        good_cfg.id = "good-watcher".into();

        let (tx, rx) = std::sync::mpsc::channel();
        let (_handle, errors) = start_with_handler_partial(
            &[bad_cfg, good_cfg],
            move |ev| {
                let _ = tx.send(ev);
            },
            |_, _| {},
        );

        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(errors[0].0, "bad-watcher");
        assert!(matches!(errors[0].1, VkError::Config(_)));

        std::thread::sleep(Duration::from_millis(300));
        std::fs::write(good_dir.path().join("ok.md"), "x").unwrap();
        let ev = rx.recv_timeout(Duration::from_secs(8)).expect("événement du watcher sain");
        assert_eq!(ev.watcher_id, "good-watcher");
        assert!(ev.path.ends_with("ok.md"));
    }

    #[test]
    fn live_watch_emits_event() {
        let d = tempfile::tempdir().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let _h = start(&[cfg(d.path())], tx).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        std::fs::write(d.path().join("nouveau.md"), "x").unwrap();
        std::fs::write(d.path().join("ignore.txt"), "x").unwrap();
        let ev = rx.recv_timeout(Duration::from_secs(8)).expect("événement");
        assert!(ev.path.ends_with("nouveau.md"));
        assert!(rx.recv_timeout(Duration::from_secs(2)).map(|e| !e.path.ends_with("ignore.txt")).unwrap_or(true));
    }
}
