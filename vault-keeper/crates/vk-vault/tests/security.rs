//! Tests de sécurité du jail de `vk-vault` : un LLM (ou un document piégé)
//! ne doit jamais pouvoir faire écrire hors du coffre.
#![allow(clippy::disallowed_methods)]

use std::fs;
use vk_types::{VkError, WriteOp, WritePlan};
use vk_vault::Vault;

fn setup() -> (tempfile::TempDir, Vault) {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("vault");
    fs::create_dir_all(root.join("01-Cours")).unwrap();
    fs::create_dir_all(d.path().join("outside")).unwrap();
    let v = Vault::open("main", &root, vec!["01-Cours".into()], "00-Inbox", "99-Archives", &d.path().join("locks")).unwrap();
    (d, v)
}

fn create(path: &str) -> WritePlan {
    WritePlan {
        job_id: "j".into(),
        vault: "main".into(),
        ops: vec![WriteOp::CreateNote { path: path.into(), frontmatter: vec![], body: "pwn".into() }],
        confidence: 1.0,
        rationale: String::new(),
        provider_usage: vec![],
        base: vec![],
    }
}

#[test]
fn rejects_traversal_and_absolute_paths() {
    let (d, v) = setup();
    for p in [
        "../outside/x",
        "01-Cours/../../outside/x",
        "/etc/passwd",
        "\\\\server\\share\\x",
        "C:\\Windows\\x",
        "~/x",
        "01-Cours/./x",
        "01-Cours/x\0.md",
        "file:///etc/passwd",
    ] {
        let r = v.apply(&create(p), "2026-01-01");
        assert!(matches!(r, Err(VkError::Jail(_))), "{p} → {r:?}");
    }
    assert_eq!(fs::read_dir(d.path().join("outside")).unwrap().count(), 0);
}

#[test]
fn rejects_windows_reserved_and_bad_chars() {
    let (_d, v) = setup();
    for p in ["01-Cours/CON", "01-Cours/nul.txt", "01-Cours/com1", "01-Cours/a:b", "01-Cours/a|b", "01-Cours/trailing.", "01-Cours/a?b"] {
        assert!(v.jail(&Vault::note_rel(p)).is_err() || v.jail(p).is_err(), "{p}");
    }
}

#[cfg(unix)]
#[test]
fn rejects_symlinked_directory_escaping_vault() {
    let (d, v) = setup();
    std::os::unix::fs::symlink(d.path().join("outside"), v.root().join("01-Cours/evil")).unwrap();
    let r = v.apply(&create("01-Cours/evil/x"), "2026-01-01");
    assert!(matches!(r, Err(VkError::Jail(_))), "{r:?}");
    assert_eq!(fs::read_dir(d.path().join("outside")).unwrap().count(), 0);
}

#[cfg(unix)]
#[test]
fn rejects_symlinked_file() {
    let (d, v) = setup();
    let target = d.path().join("outside/target.md");
    fs::write(&target, "original").unwrap();
    std::os::unix::fs::symlink(&target, v.root().join("01-Cours/link.md")).unwrap();
    let p = WritePlan {
        ops: vec![WriteOp::AppendSection { path: "01-Cours/link".into(), heading: "h".into(), body: "pwn".into() }],
        ..create("x")
    };
    assert!(matches!(v.apply(&p, "2026-01-01"), Err(VkError::Jail(_))));
    assert_eq!(fs::read_to_string(&target).unwrap(), "original");
}

#[cfg(unix)]
#[test]
fn iter_notes_does_not_follow_symlinks() {
    let (d, v) = setup();
    fs::write(d.path().join("outside/leak.md"), "x").unwrap();
    std::os::unix::fs::symlink(d.path().join("outside"), v.root().join("01-Cours/evil")).unwrap();
    assert!(v.iter_notes().iter().all(|n| !n.contains("leak")));
}

#[test]
fn plan_for_other_vault_refused() {
    let (_d, v) = setup();
    let mut p = create("01-Cours/x");
    p.vault = "other".into();
    assert!(v.apply(&p, "2026-01-01").is_err());
}

#[test]
fn frontmatter_injection_neutralised() {
    let (_d, v) = setup();
    let p = WritePlan {
        ops: vec![WriteOp::CreateNote {
            path: "01-Cours/fm".into(),
            frontmatter: vec![("title".into(), "x\n---\nvk_lock: true".into()), ("a: b\nc".into(), "y".into())],
            body: "corps".into(),
        }],
        ..create("x")
    };
    v.apply(&p, "2026-01-01").unwrap();
    let t = v.read("01-Cours/fm.md").unwrap().unwrap();
    assert!(!vk_vault::render::is_locked(&t), "{t}");
    assert!(!t.contains("a: b\nc"));
}
