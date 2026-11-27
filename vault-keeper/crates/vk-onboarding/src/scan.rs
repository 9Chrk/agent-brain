//! Analyse **en lecture seule** du dossier choisi pour le coffre : coffre, dossier
//! parent de plusieurs coffres, dossier vide, inexistant, ou situé dans un coffre.
//! Ne crée, n'écrit et ne supprime rien. Bornée (profondeur, entrées lues, résultats).

use std::fs;
use std::path::{Path, PathBuf};
use vk_types::{FoundVault, VaultScan, VaultScanKind};

/// Profondeur maximale de recherche sous le dossier choisi.
pub const MAX_DEPTH: usize = 2;
/// Nombre maximal d'entrées de dossier lues pendant la recherche.
pub const MAX_ENTRIES: usize = 2000;
/// Nombre maximal de coffres renvoyés.
pub const MAX_VAULTS: usize = 50;
/// Plafond du comptage de notes d'un coffre.
const MAX_NOTES_COUNT: u32 = 10_000;

fn is_vault(dir: &Path) -> bool {
    fs::symlink_metadata(dir.join(".obsidian")).map(|m| m.is_dir()).unwrap_or(false)
}

fn dir_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string())
}

fn found(p: &Path) -> FoundVault {
    let mut n: u32 = 0;
    if let Ok(rd) = fs::read_dir(p) {
        for e in rd.flatten().take(MAX_NOTES_COUNT as usize) {
            let is_md = e.path().extension().map(|x| x.eq_ignore_ascii_case("md")).unwrap_or(false);
            if is_md && e.file_type().map(|t| t.is_file()).unwrap_or(false) {
                n += 1;
            }
        }
    }
    FoundVault { name: dir_name(p), path: p.display().to_string(), notes_estimate: Some(n) }
}

fn skipped(name: &str) -> bool {
    name.starts_with('.') || name == "node_modules"
}

/// Premier ancêtre (parent, grand-parent…) contenant `.obsidian/`.
fn enclosing_vault(p: &Path) -> Option<PathBuf> {
    p.ancestors().skip(1).find(|a| !a.as_os_str().is_empty() && is_vault(a)).map(Path::to_path_buf)
}

fn scan(path: String, kind: VaultScanKind, vaults: Vec<FoundVault>, truncated: bool, message: Option<String>) -> VaultScan {
    VaultScan { path, kind, vaults, truncated, message }
}

/// Analyse `input` (chemin absolu ou commençant par `~`).
pub fn scan_vault_path(input: &str) -> VaultScan {
    let input = input.trim();
    if input.is_empty() {
        return scan(String::new(), VaultScanKind::Invalid, vec![], false, Some("Indique un dossier.".into()));
    }
    let p = vk_config::expand_home(input);
    let shown = p.display().to_string();
    let inside = |p: &Path| enclosing_vault(p).map(|v| found(&v));

    let meta = match fs::metadata(&p) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return match inside(&p) {
                Some(v) => scan(shown, VaultScanKind::InsideVault, vec![v], false, None),
                None => scan(shown, VaultScanKind::Missing, vec![], false, None),
            };
        }
        Err(e) => return scan(shown, VaultScanKind::Invalid, vec![], false, Some(format!("Dossier illisible : {e}"))),
    };
    if !meta.is_dir() {
        return scan(shown, VaultScanKind::Invalid, vec![], false, Some("Ce chemin est un fichier, pas un dossier.".into()));
    }
    if let Err(e) = fs::read_dir(&p) {
        return scan(shown, VaultScanKind::Invalid, vec![], false, Some(format!("Dossier illisible : {e}")));
    }
    if is_vault(&p) {
        return scan(shown, VaultScanKind::Vault, vec![found(&p)], false, None);
    }
    if let Some(v) = inside(&p) {
        return scan(shown, VaultScanKind::InsideVault, vec![v], false, None);
    }

    // Recherche en largeur, bornée.
    let mut vaults: Vec<PathBuf> = Vec::new();
    let mut level = vec![p.clone()];
    let (mut reads, mut truncated) = (0usize, false);
    'outer: for depth in 1..=MAX_DEPTH {
        let mut next = Vec::new();
        for dir in &level {
            let Ok(rd) = fs::read_dir(dir) else { continue };
            for e in rd.flatten() {
                reads += 1;
                if reads > MAX_ENTRIES {
                    truncated = true;
                    break 'outer;
                }
                let Ok(t) = e.file_type() else { continue };
                if !t.is_dir() || t.is_symlink() || skipped(&e.file_name().to_string_lossy()) {
                    continue;
                }
                let sub = e.path();
                if is_vault(&sub) {
                    if vaults.len() >= MAX_VAULTS {
                        truncated = true;
                        break 'outer;
                    }
                    vaults.push(sub);
                } else if depth < MAX_DEPTH {
                    next.push(sub);
                }
            }
        }
        level = next;
    }
    if vaults.is_empty() {
        return scan(shown, VaultScanKind::Empty, vec![], truncated, None);
    }
    vaults.sort();
    scan(shown, VaultScanKind::Parent, vaults.iter().map(|v| found(v)).collect(), truncated, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_vault(p: &Path) {
        fs::create_dir_all(p.join(".obsidian")).unwrap();
    }

    #[test]
    fn vault() {
        let t = tempfile::tempdir().unwrap();
        mk_vault(t.path());
        fs::write(t.path().join("a.md"), "x").unwrap();
        fs::write(t.path().join("b.txt"), "x").unwrap();
        let s = scan_vault_path(&t.path().display().to_string());
        assert_eq!(s.kind, VaultScanKind::Vault);
        assert_eq!(s.vaults.len(), 1);
        assert_eq!(s.vaults[0].notes_estimate, Some(1));
    }

    #[test]
    fn parent_finds_depth_one_and_two_skips_hidden_and_symlinks() {
        let t = tempfile::tempdir().unwrap();
        let r = t.path();
        mk_vault(&r.join("Cours"));
        mk_vault(&r.join("groupe/Perso"));
        mk_vault(&r.join(".cache/Cache"));
        mk_vault(&r.join("node_modules/X"));
        mk_vault(&r.join("a/b/Trop-profond"));
        #[cfg(unix)]
        {
            mk_vault(&r.join("reel"));
            std::os::unix::fs::symlink(r.join("reel"), r.join("lien")).unwrap();
        }
        let s = scan_vault_path(&r.display().to_string());
        assert_eq!(s.kind, VaultScanKind::Parent);
        let names: Vec<_> = s.vaults.iter().map(|v| v.name.as_str()).collect();
        #[cfg(unix)]
        assert_eq!(names, ["Cours", "Perso", "reel"]);
        #[cfg(not(unix))]
        assert_eq!(names, ["Cours", "Perso"]);
        assert!(!s.truncated);
    }

    #[test]
    fn empty_missing_invalid() {
        let t = tempfile::tempdir().unwrap();
        fs::create_dir(t.path().join("vide")).unwrap();
        assert_eq!(scan_vault_path(&t.path().join("vide").display().to_string()).kind, VaultScanKind::Empty);
        assert_eq!(scan_vault_path(&t.path().join("nope").display().to_string()).kind, VaultScanKind::Missing);
        fs::write(t.path().join("f.txt"), "x").unwrap();
        let s = scan_vault_path(&t.path().join("f.txt").display().to_string());
        assert_eq!(s.kind, VaultScanKind::Invalid);
        assert!(s.message.is_some());
        assert_eq!(scan_vault_path("  ").kind, VaultScanKind::Invalid);
    }

    #[test]
    fn inside_vault() {
        let t = tempfile::tempdir().unwrap();
        mk_vault(&t.path().join("Mon"));
        fs::create_dir_all(t.path().join("Mon/sous/dossier")).unwrap();
        let s = scan_vault_path(&t.path().join("Mon/sous").display().to_string());
        assert_eq!(s.kind, VaultScanKind::InsideVault);
        assert_eq!(s.vaults[0].name, "Mon");
        // inexistant mais sous un coffre
        assert_eq!(scan_vault_path(&t.path().join("Mon/neuf").display().to_string()).kind, VaultScanKind::InsideVault);
    }

    #[test]
    fn bounds() {
        let t = tempfile::tempdir().unwrap();
        for i in 0..(MAX_VAULTS + 5) {
            mk_vault(&t.path().join(format!("v{i:03}")));
        }
        let s = scan_vault_path(&t.path().display().to_string());
        assert_eq!(s.kind, VaultScanKind::Parent);
        assert_eq!(s.vaults.len(), MAX_VAULTS);
        assert!(s.truncated);
    }

    #[test]
    fn read_only() {
        let t = tempfile::tempdir().unwrap();
        fs::create_dir(t.path().join("x")).unwrap();
        scan_vault_path(&t.path().display().to_string());
        assert!(!t.path().join(".obsidian").exists() && !t.path().join("x/.obsidian").exists());
    }
}
