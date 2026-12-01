//! `vk sync <watcher>` via le binaire, isolé (VK_HOME temporaire).
#![allow(clippy::disallowed_methods)]

use std::path::{Path, PathBuf};
use std::process::Command;

fn vk(home: &Path, args: &[&str]) -> (bool, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_vk"))
        .args(args)
        .env("VK_HOME", home)
        .env("VK_SECRETS", "memory")
        .env("VK_PRESETS", PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../presets"))
        .env_remove("VK_CHILD")
        .output()
        .unwrap();
    (o.status.success(), String::from_utf8_lossy(&o.stdout).into_owned() + &String::from_utf8_lossy(&o.stderr))
}

#[test]
fn sync_met_en_file_puis_deduplique() {
    let d = tempfile::tempdir().unwrap();
    let (home, vault, src) = (d.path().join("home"), d.path().join("Coffre"), d.path().join("Cours"));
    let dir = src.join("BA1").join("INFO").join("F101 Prog");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir_all(&vault).unwrap();
    std::fs::create_dir_all(home.join("config")).unwrap();
    std::fs::write(dir.join("cours.md"), "# Cours\nTexte").unwrap();
    std::fs::write(dir.join(".cache.md"), "caché").unwrap();
    let profile = format!(
        "version = 1\n[[vaults]]\nid = 'main'\npath = '{v}'\npolicy = 'auto'\n[vaults.folders.\"BA1\"]\n\n[[watchers]]\nid = 'ulb'\npath = '{s}'\nvault = 'main'\npipeline = 'cours-sync'\nmirror = true\ninclude = ['*.md']\n",
        v = vault.display(),
        s = src.display()
    );
    std::fs::write(home.join("config/profile.toml"), profile).unwrap();

    let (ok, o) = vk(&home, &["--json", "sync", "ulb", "--run"]);
    assert!(ok, "{o}");
    let v: serde_json::Value = serde_json::from_str(&o).unwrap();
    assert_eq!(
        (v["report"]["scanned"].as_u64(), v["report"]["enqueued"].as_u64(), v["processed"].as_u64()),
        (Some(1), Some(1), Some(1)),
        "{o}"
    );
    assert!(vault.join("BA1/INFO/F101 Prog/cours.md").is_file());

    let (ok, o) = vk(&home, &["sync", "ulb"]);
    assert!(ok && o.contains("0 mis en file, 1 inchangé"), "{o}");
    let (ok, o) = vk(&home, &["sync", "inconnu"]);
    assert!(!ok, "{o}");
}
