use super::*;
use vk_types::WriteOp;

pub(crate) fn setup() -> (tempfile::TempDir, Vault) {
    let d = tempfile::tempdir().unwrap();
    let root = d.path().join("vault");
    fs::create_dir_all(root.join("01-Cours")).unwrap();
    let v = Vault::open("main", &root, vec!["01-Cours".into(), "02-Projets".into()], "00-Inbox", "99-Archives", &d.path().join("locks"))
        .unwrap();
    (d, v)
}

fn plan(ops: Vec<WriteOp>) -> WritePlan {
    WritePlan {
        job_id: "j".into(),
        vault: "main".into(),
        ops,
        confidence: 1.0,
        rationale: String::new(),
        provider_usage: vec![],
        base: vec![],
    }
}

fn create(path: &str, body: &str) -> WriteOp {
    WriteOp::CreateNote { path: path.into(), frontmatter: vec![("title".into(), "T".into())], body: body.into() }
}

#[test]
fn create_then_undo() {
    let (_d, v) = setup();
    let r = v.apply(&plan(vec![create("01-Cours/Algèbre", "# A\ncontenu")]), "2026-01-01").unwrap();
    assert_eq!(r.written, vec!["01-Cours/Algèbre.md"]);
    let text = v.read("01-Cours/Algèbre.md").unwrap().unwrap();
    assert!(text.starts_with("---\ntitle: T\n---\n# A"));
    v.revert(&r.undo[0]).unwrap();
    assert!(!v.exists("01-Cours/Algèbre.md"));
}

#[test]
fn create_on_existing_appends_never_overwrites() {
    let (_d, v) = setup();
    v.apply(&plan(vec![create("01-Cours/X", "premier")]), "2026-01-01").unwrap();
    v.apply(&plan(vec![create("01-Cours/X", "second")]), "2026-01-02").unwrap();
    let t = v.read("01-Cours/X.md").unwrap().unwrap();
    assert!(t.contains("premier") && t.contains("## Ajout du 2026-01-02") && t.contains("second"));
}

#[test]
fn chained_ops_on_same_file() {
    let (_d, v) = setup();
    let r = v
        .apply(
            &plan(vec![
                create("01-Cours/Y", "corps"),
                WriteOp::AppendBullet { path: "01-Cours/Y".into(), section: "Faits".into(), bullet: "un fait".into() },
                WriteOp::AddLink { from: "01-Cours/Y".into(), to: "01-Cours/Z".into(), label: "Z".into() },
            ]),
            "2026-01-01",
        )
        .unwrap();
    assert_eq!(r.written.len(), 1);
    let t = v.read("01-Cours/Y.md").unwrap().unwrap();
    assert!(t.contains("- 2026-01-01 : un fait") && t.contains("[[01-Cours/Z|Z]]"));
    // undo restaure l'absence
    v.revert(&r.undo[0]).unwrap();
    assert!(!v.exists("01-Cours/Y.md"));
}

#[test]
fn conflict_when_file_changed_since_planning() {
    let (_d, v) = setup();
    v.apply(&plan(vec![create("01-Cours/C", "v1")]), "2026-01-01").unwrap();
    let fp = v.fingerprint("01-Cours/C.md").unwrap();
    // modification externe (Obsidian)
    fs::write(v.root().join("01-Cours").join("C.md"), "modifié à la main").unwrap();
    let mut p = plan(vec![WriteOp::AppendSection { path: "01-Cours/C".into(), heading: "h".into(), body: "b".into() }]);
    p.base = vec![("01-Cours/C.md".into(), fp)];
    assert!(matches!(v.apply(&p, "2026-01-02"), Err(VkError::Conflict(_))));
}

#[test]
fn undo_refuses_if_modified_after_apply() {
    let (_d, v) = setup();
    let r = v.apply(&plan(vec![create("01-Cours/U", "x")]), "2026-01-01").unwrap();
    fs::write(v.root().join("01-Cours").join("U.md"), "édité par l'utilisateur").unwrap();
    assert!(matches!(v.revert(&r.undo[0]), Err(VkError::Conflict(_))));
    assert!(v.exists("01-Cours/U.md"));
}

#[test]
fn locked_note_untouchable() {
    let (_d, v) = setup();
    fs::write(v.root().join("01-Cours").join("L.md"), "---\nvk_lock: true\n---\nx").unwrap();
    let p = plan(vec![WriteOp::AppendBullet { path: "01-Cours/L".into(), section: "S".into(), bullet: "b".into() }]);
    assert!(matches!(v.apply(&p, "2026-01-01"), Err(VkError::Locked(_))));
}

#[test]
fn folder_not_allowed() {
    let (_d, v) = setup();
    assert!(matches!(v.apply(&plan(vec![create("Secret/X", "x")]), "2026-01-01"), Err(VkError::FolderNotAllowed(_))));
    // l'inbox est toujours autorisée
    v.apply(&plan(vec![create("00-Inbox/X", "x")]), "2026-01-01").unwrap();
}

#[test]
fn plan_is_all_or_nothing() {
    let (_d, v) = setup();
    let p = plan(vec![create("01-Cours/OK", "x"), create("Interdit/KO", "y")]);
    assert!(v.apply(&p, "2026-01-01").is_err());
    assert!(!v.exists("01-Cours/OK.md"), "aucune écriture partielle");
}

#[test]
fn move_to_inbox_and_undo() {
    let (_d, v) = setup();
    v.apply(&plan(vec![create("01-Cours/M", "x")]), "2026-01-01").unwrap();
    let r = v.apply(&plan(vec![WriteOp::MoveToInbox { path: "01-Cours/M.md".into(), reason: "doute".into() }]), "2026-01-01").unwrap();
    assert!(v.exists("00-Inbox/M.md") && !v.exists("01-Cours/M.md"));
    v.revert(&r.undo[0]).unwrap();
    assert!(!v.exists("00-Inbox/M.md") && v.exists("01-Cours/M.md"));
}

#[test]
fn rollback_of_interrupted_move_is_idempotent_during_copy_and_after_source_removal() {
    let (_d, vault) = setup();
    let source = "01-Cours/M.md";
    let destination = "00-Inbox/M.md";
    let body = "# note";
    let report = ApplyReport {
        written: vec![destination.into()],
        undo: vec![UndoEntry {
            vault: vault.id.clone(),
            path: destination.into(),
            before: None,
            after_sha: sha256_hex(body.as_bytes()),
            moved_from: Some(source.into()),
        }],
        ..ApplyReport::default()
    };

    vault.atomic_write(&vault.jail(source).unwrap(), body.as_bytes()).unwrap();
    for source_removed in [false, true] {
        vault.atomic_write(&vault.jail(destination).unwrap(), body.as_bytes()).unwrap();
        if source_removed {
            fs::remove_file(vault.jail(source).unwrap()).unwrap();
        }
        vault.rollback_intent(&report).unwrap();
        vault.rollback_intent(&report).unwrap();
        assert_eq!(vault.read(source).unwrap().as_deref(), Some(body));
        assert!(!vault.exists(destination));
    }
}

#[test]
fn archive_is_immutable_and_idempotent() {
    let (_d, v) = setup();
    let a = v.archive_raw(b"brut", "../../cours.pdf", ("2026", "11")).unwrap();
    assert!(a.starts_with("99-Archives/2026/11/") && a.ends_with("cours.pdf"));
    let b = v.archive_raw(b"brut", "../../cours.pdf", ("2026", "11")).unwrap();
    assert_eq!(a, b);
}

#[test]
fn preview_matches_apply() {
    let (_d, v) = setup();
    let p =
        plan(vec![create("01-Cours/P", "c"), WriteOp::AppendBullet { path: "01-Cours/P".into(), section: "S".into(), bullet: "b".into() }]);
    let pv = v.preview(&p, "2026-01-01").unwrap();
    assert_eq!(pv.len(), 2);
    v.apply(&p, "2026-01-01").unwrap();
    assert_eq!(v.read("01-Cours/P.md").unwrap().unwrap(), pv[1].after);
}

#[test]
fn iter_notes_lists_md() {
    let (_d, v) = setup();
    v.apply(&plan(vec![create("01-Cours/A", "x"), create("02-Projets/B", "y")]), "2026-01-01").unwrap();
    assert_eq!(v.iter_notes(), vec!["01-Cours/A", "02-Projets/B"]);
}

#[test]
fn purge_raw_archive_deletes_only_matching_archive_file() {
    let (_d, v) = setup();
    let bytes = b"contenu brut";
    let sha = sha256_hex(bytes);
    let rel = v.archive_raw(bytes, "doc.txt", ("2026", "11")).unwrap();
    // Mauvaise empreinte : refus, fichier conservé.
    assert!(matches!(v.purge_raw_archive(&rel, &sha256_hex(b"autre")), Err(VkError::Conflict(_))));
    assert!(v.exists(&rel));
    // Bonne empreinte : supprimé ; deuxième appel = Ok(false).
    assert!(v.purge_raw_archive(&rel, &sha).unwrap());
    assert!(!v.exists(&rel));
    assert!(!v.purge_raw_archive(&rel, &sha).unwrap());
}

#[test]
fn purge_raw_archive_refuses_outside_archive_dir() {
    let (_d, v) = setup();
    v.apply(&plan(vec![create("01-Cours/N", "x")]), "2026-01-01").unwrap();
    let content = v.read("01-Cours/N.md").unwrap().unwrap();
    let sha = sha256_hex(content.as_bytes());
    assert!(matches!(v.purge_raw_archive("01-Cours/N.md", &sha), Err(VkError::Jail(_))));
    assert!(matches!(v.purge_raw_archive("99-Archives/../01-Cours/N.md", &sha), Err(VkError::Jail(_))));
    assert!(matches!(v.purge_raw_archive("/etc/passwd", &sha), Err(VkError::Jail(_))));
    assert!(v.exists("01-Cours/N.md"));
}

#[cfg(unix)]
#[test]
fn purge_raw_archive_never_follows_symlinks() {
    let (d, v) = setup();
    let outside = d.path().join("outside.txt");
    fs::write(&outside, b"precieux").unwrap();
    let dir = v.jail("99-Archives/2026/11/x").unwrap().parent().unwrap().to_path_buf();
    fs::create_dir_all(&dir).unwrap();
    std::os::unix::fs::symlink(&outside, dir.join("x")).unwrap();
    assert!(v.purge_raw_archive("99-Archives/2026/11/x", &sha256_hex(b"precieux")).is_err());
    assert!(outside.exists());
}
