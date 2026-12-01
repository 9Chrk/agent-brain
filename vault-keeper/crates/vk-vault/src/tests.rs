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

#[cfg(unix)]
struct RestoreMode {
    path: PathBuf,
    mode: u32,
}

#[cfg(unix)]
impl Drop for RestoreMode {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&self.path, fs::Permissions::from_mode(self.mode));
    }
}

#[cfg(unix)]
fn chmod(path: &Path, mode: u32, restore: u32) -> RestoreMode {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    RestoreMode { path: path.to_path_buf(), mode: restore }
}

// --- VK-11 : revert_unlocked move-undo & read error handling ---

#[test]
fn revert_missing_destination_is_ok() {
    let (_d, v) = setup();
    let r = v.apply(&plan(vec![create("01-Cours/Gone", "corps")]), "2026-01-01").unwrap();
    fs::remove_file(v.jail("01-Cours/Gone.md").unwrap()).unwrap();
    assert!(v.revert(&r.undo[0]).is_ok());
}

#[cfg(unix)]
#[test]
fn revert_unreadable_destination_returns_err() {
    let (_d, v) = setup();
    let r = v.apply(&plan(vec![create("01-Cours/Secret", "corps")]), "2026-01-01").unwrap();
    let abs = v.jail("01-Cours/Secret.md").unwrap();
    let _guard = chmod(&abs, 0o000, 0o644);
    let res = v.revert(&r.undo[0]);
    assert!(matches!(res, Err(VkError::Other(_))), "attendu Err(Other), reçu {res:?}");
}

#[cfg(unix)]
#[test]
fn revert_move_failed_removal_and_idempotent_retry_preserves_external_edits() {
    let (_d, v) = setup();
    v.apply(&plan(vec![create("01-Cours/Mv", "contenu")]), "2026-01-01").unwrap();
    let r = v.apply(&plan(vec![WriteOp::MoveToInbox { path: "01-Cours/Mv.md".into(), reason: "doute".into() }]), "2026-01-01").unwrap();
    let entry = &r.undo[0];
    let src_abs = v.jail("01-Cours/Mv.md").unwrap();
    let dst_abs = v.jail("00-Inbox/Mv.md").unwrap();
    let inbox_dir = dst_abs.parent().unwrap().to_path_buf();

    // Empêcher la suppression dans 00-Inbox tout en gardant la lecture possible.
    let guard = chmod(&inbox_dir, 0o555, 0o755);
    let err = v.revert(entry);
    assert!(matches!(err, Err(VkError::Other(_))), "la suppression échouée doit remonter Err, reçu {err:?}");
    // La source a été recréée et la destination existe encore.
    assert!(src_abs.exists());
    assert!(dst_abs.exists());
    drop(guard);

    // Si la source est modifiée externement avant la reprise : Conflict et édition préservée.
    let original_bytes = fs::read(&src_abs).unwrap();
    fs::write(&src_abs, b"edition externe avant retry").unwrap();
    assert!(matches!(v.revert(entry), Err(VkError::Conflict(_))));
    assert_eq!(fs::read(&src_abs).unwrap(), b"edition externe avant retry");
    assert!(dst_abs.exists());

    // Restauration de l'empreinte attendue sur la source -> reprise idempotente réussit et supprime dst.
    fs::write(&src_abs, &original_bytes).unwrap();
    v.revert(entry).unwrap();
    assert!(src_abs.exists());
    assert!(!dst_abs.exists());

    // Deuxième tentative après édition externe de la source : Ok et édition externe préservée.
    fs::write(&src_abs, b"edition externe apres revert").unwrap();
    v.revert(entry).unwrap();
    assert_eq!(fs::read(&src_abs).unwrap(), b"edition externe apres revert");
}

// --- VK-12 : scan_notes reporting traversal errors ---

#[cfg(unix)]
#[test]
fn scan_notes_reports_unreadable_subdir_while_returning_readable_notes() {
    let (_d, v) = setup();
    v.apply(&plan(vec![create("01-Cours/OK", "ok"), create("02-Projets/AlsoOK", "ok")]), "2026-01-01").unwrap();
    let blocked = v.root().join("01-Cours/Blocked");
    fs::create_dir_all(&blocked).unwrap();
    fs::write(blocked.join("Hidden.md"), "secret").unwrap();
    let _guard = chmod(&blocked, 0o000, 0o755);

    let scan = v.scan_notes();
    assert_eq!(scan.notes, vec!["01-Cours/OK", "02-Projets/AlsoOK"]);
    assert!(!scan.errors.is_empty(), "attendu au moins une erreur de parcours");
    assert!(scan.errors.iter().any(|e| e.contains("01-Cours/Blocked")), "{:?}", scan.errors);
    assert_eq!(v.iter_notes(), scan.notes);
}

// --- VK-18 : iter_notes_bounded ---

#[test]
fn iter_notes_bounded_truncates_deterministically() {
    let (_d, v) = setup();
    v.apply(
        &plan(vec![create("01-Cours/A", "a"), create("01-Cours/B", "b"), create("02-Projets/C", "c"), create("02-Projets/D", "d")]),
        "2026-01-01",
    )
    .unwrap();

    let (empty, trunc0) = v.iter_notes_bounded(0);
    assert!(empty.is_empty());
    assert!(trunc0);

    let (first_two, trunc2) = v.iter_notes_bounded(2);
    assert_eq!(first_two, vec!["01-Cours/A", "01-Cours/B"]);
    assert!(trunc2);

    let (all, trunc4) = v.iter_notes_bounded(4);
    assert_eq!(all, vec!["01-Cours/A", "01-Cours/B", "02-Projets/C", "02-Projets/D"]);
    assert!(!trunc4);
    assert_eq!(all, v.iter_notes());

    let (more, trunc10) = v.iter_notes_bounded(10);
    assert_eq!(more, all);
    assert!(!trunc10);
}

#[test]
fn iter_notes_bounded_zero_on_empty_vault_is_not_truncated() {
    let (_d, v) = setup();
    let (notes, truncated) = v.iter_notes_bounded(0);
    assert!(notes.is_empty());
    assert!(!truncated);
}

// --- VK-28 : archive_raw SHA verification & disambiguation ---

#[test]
fn archive_raw_disambiguates_when_existing_file_has_different_bytes() {
    let (_d, v) = setup();
    let bytes = b"document original";
    let sha = sha256_hex(bytes);
    let primary = format!("99-Archives/2026/11/{}-cours.pdf", &sha[..8]);
    let primary_abs = v.jail(&primary).unwrap();
    fs::create_dir_all(primary_abs.parent().unwrap()).unwrap();
    fs::write(&primary_abs, b"fichier etranger preexistant").unwrap();

    let rel = v.archive_raw(bytes, "cours.pdf", ("2026", "11")).unwrap();
    assert_ne!(rel, primary);
    assert_eq!(v.fingerprint(&rel).unwrap().as_deref(), Some(sha.as_str()));
    assert_eq!(fs::read(&primary_abs).unwrap(), b"fichier etranger preexistant");

    // Idempotent sur second appel.
    let rel2 = v.archive_raw(bytes, "cours.pdf", ("2026", "11")).unwrap();
    assert_eq!(rel, rel2);

    // Double collision (chemin sha complet occupé aussi) -> suffixe -2.
    let full_path = format!("99-Archives/2026/11/{sha}-cours.pdf");
    assert_eq!(rel, full_path);
    fs::write(v.jail(&full_path).unwrap(), b"autre collision").unwrap();
    let rel3 = v.archive_raw(bytes, "cours.pdf", ("2026", "11")).unwrap();
    assert_ne!(rel3, primary);
    assert_ne!(rel3, full_path);
    assert_eq!(v.fingerprint(&rel3).unwrap().as_deref(), Some(sha.as_str()));
}

// --- VK-35 : update_graph_config_with_intent ---

#[test]
fn update_graph_config_with_intent_persists_before_write_and_checks_conflict() {
    let (_d, v) = setup();
    let initial = r#"{"colorGroups":[]}"#;
    let first = v
        .update_graph_config_with_intent(
            None,
            |before| {
                assert!(before.is_none());
                Ok(initial.into())
            },
            |report| {
                assert_eq!(report.written, vec![".obsidian/graph.json"]);
                assert!(!v.exists(".obsidian/graph.json"), "persist doit s'exécuter avant l'écriture");
                Ok(())
            },
        )
        .unwrap()
        .unwrap();
    assert_eq!(v.read_utf8_strict(".obsidian/graph.json").unwrap().as_deref(), Some(initial));

    // Échec de persist -> aucune écriture disque.
    let before_sha = sha256_hex(initial.as_bytes());
    let fail = v.update_graph_config_with_intent(
        Some(&before_sha),
        |_| Ok(r#"{"colorGroups":[{"query":"tag:#a"}]}"#.into()),
        |_| Err(VkError::Other("disque journal plein".into())),
    );
    assert!(matches!(fail, Err(VkError::Other(_))));
    assert_eq!(v.read_utf8_strict(".obsidian/graph.json").unwrap().as_deref(), Some(initial));

    // Modification externe entre lecture et mise à jour -> Conflict.
    let external = r#"{"colorGroups":[{"query":"tag:#ext"}]}"#;
    fs::write(v.jail(".obsidian/graph.json").unwrap(), external).unwrap();
    let conflict =
        v.update_graph_config_with_intent(Some(&before_sha), |_| Ok(r#"{"colorGroups":[{"query":"tag:#new"}]}"#.into()), |_| Ok(()));
    assert!(matches!(conflict, Err(VkError::Conflict(_))));
    assert_eq!(v.read_utf8_strict(".obsidian/graph.json").unwrap().as_deref(), Some(external));

    // Inchangé -> Ok(None) sans appeler persist.
    let ext_sha = sha256_hex(external.as_bytes());
    let mut persist_called = false;
    let noop = v
        .update_graph_config_with_intent(
            Some(&ext_sha),
            |b| Ok(b.unwrap().to_string()),
            |_| {
                persist_called = true;
                Ok(())
            },
        )
        .unwrap();
    assert!(noop.is_none());
    assert!(!persist_called);

    // Vérifie que l'undo initial fonctionne une fois rétabli.
    fs::write(v.jail(".obsidian/graph.json").unwrap(), initial).unwrap();
    v.revert(&first).unwrap();
    assert!(!v.exists(".obsidian/graph.json"));
}

#[test]
fn update_graph_config_never_overwrites_non_utf8_file() {
    let (_d, v) = setup();
    let abs = v.jail(".obsidian/graph.json").unwrap();
    fs::create_dir_all(abs.parent().unwrap()).unwrap();
    let bad_bytes = b"{\"k\":\"caf\xe9\"}";
    fs::write(&abs, bad_bytes).unwrap();

    let res = v.update_graph_config_with_intent(None, |_| Ok("{}".into()), |_| Ok(()));
    assert!(matches!(res, Err(VkError::InvalidOutput(_))), "reçu {res:?}");
    assert_eq!(fs::read(&abs).unwrap(), bad_bytes);

    let res2 = v.write_graph_config("{}");
    assert!(matches!(res2, Err(VkError::InvalidOutput(_))), "reçu {res2:?}");
    assert_eq!(fs::read(&abs).unwrap(), bad_bytes);
}

// --- VK-43 : strict UTF-8 validation & raw-byte fingerprinting ---

#[test]
fn non_utf8_note_fingerprint_is_raw_and_modifications_are_rejected() {
    let (_d, v) = setup();
    let latin1 = b"# Caf\xe9\nContenu latin-1\n";
    let abs = v.jail("01-Cours/Latin1.md").unwrap();
    fs::write(&abs, latin1).unwrap();

    // Fingerprint basé sur les octets bruts (pas UTF-8 lossy).
    let expected_raw_sha = sha256_hex(latin1);
    let lossy_sha = sha256_hex(String::from_utf8_lossy(latin1).as_bytes());
    assert_ne!(expected_raw_sha, lossy_sha);
    assert_eq!(v.fingerprint("01-Cours/Latin1.md").unwrap().as_deref(), Some(expected_raw_sha.as_str()));
    assert!(matches!(v.read_utf8_strict("01-Cours/Latin1.md"), Err(VkError::InvalidOutput(_))));

    // preview et apply refusent proprement sans toucher aux octets sur disque.
    let p = plan(vec![WriteOp::AppendSection { path: "01-Cours/Latin1".into(), heading: "Ajout".into(), body: "nouveau".into() }]);
    assert!(matches!(v.preview(&p, "2026-01-01"), Err(VkError::InvalidOutput(_))));
    assert!(matches!(v.apply(&p, "2026-01-01"), Err(VkError::InvalidOutput(_))));
    assert_eq!(fs::read(&abs).unwrap(), latin1);

    // Une note UTF-8 valide se modifie et se restaure à l'octet près.
    let utf8_orig = "---\ntitle: Café\n---\n# Café\n";
    let utf8_abs = v.jail("01-Cours/Utf8.md").unwrap();
    fs::write(&utf8_abs, utf8_orig.as_bytes()).unwrap();
    let p_ok = plan(vec![WriteOp::AppendSection { path: "01-Cours/Utf8".into(), heading: "Suite".into(), body: "texte".into() }]);
    let report = v.apply(&p_ok, "2026-01-02").unwrap();
    assert_ne!(fs::read(&utf8_abs).unwrap(), utf8_orig.as_bytes());
    v.revert(&report.undo[0]).unwrap();
    assert_eq!(fs::read(&utf8_abs).unwrap(), utf8_orig.as_bytes());
}

// --- VK-68 : Vault::revert_reconciling ---

#[test]
fn revert_reconciling_is_idempotent_and_preserves_external_edit_conflicts() {
    let (_d, v) = setup();

    // 1. Modification d'une note existante : double revert_reconciling = Ok.
    let orig = "---\ntitle: R\n---\n# R\n";
    fs::write(v.jail("01-Cours/R.md").unwrap(), orig).unwrap();
    let r_mod = v
        .apply(&plan(vec![WriteOp::AppendSection { path: "01-Cours/R".into(), heading: "H".into(), body: "B".into() }]), "2026-01-02")
        .unwrap();
    v.revert_reconciling(&r_mod.undo[0]).unwrap();
    assert_eq!(v.read_utf8_strict("01-Cours/R.md").unwrap().as_deref(), Some(orig));
    // Deuxième appel (déjà dans l'état restauré) : Ok.
    v.revert_reconciling(&r_mod.undo[0]).unwrap();
    // Modification externe après coup (ni `before` ni `after_sha`) : Conflict.
    fs::write(v.jail("01-Cours/R.md").unwrap(), "edition utilisateur").unwrap();
    assert!(matches!(v.revert_reconciling(&r_mod.undo[0]), Err(VkError::Conflict(_))));
    assert_eq!(v.read_utf8_strict("01-Cours/R.md").unwrap().as_deref(), Some("edition utilisateur"));

    // 2. Création de note : double revert_reconciling = Ok.
    let r_create = v.apply(&plan(vec![create("01-Cours/New", "x")]), "2026-01-01").unwrap();
    v.revert_reconciling(&r_create.undo[0]).unwrap();
    assert!(!v.exists("01-Cours/New.md"));
    v.revert_reconciling(&r_create.undo[0]).unwrap();

    // 3. Déplacement : double revert_reconciling = Ok ; édition externe sur dst = Conflict.
    v.apply(&plan(vec![create("01-Cours/MoveR", "corps")]), "2026-01-01").unwrap();
    let r_move =
        v.apply(&plan(vec![WriteOp::MoveToInbox { path: "01-Cours/MoveR.md".into(), reason: "test".into() }]), "2026-01-01").unwrap();
    v.revert_reconciling(&r_move.undo[0]).unwrap();
    assert!(v.exists("01-Cours/MoveR.md") && !v.exists("00-Inbox/MoveR.md"));
    v.revert_reconciling(&r_move.undo[0]).unwrap();

    // Conflit sur dst modifié externement :
    let r_move2 =
        v.apply(&plan(vec![WriteOp::MoveToInbox { path: "01-Cours/MoveR.md".into(), reason: "test2".into() }]), "2026-01-01").unwrap();
    fs::write(v.jail("00-Inbox/MoveR.md").unwrap(), "modifie dans inbox").unwrap();
    assert!(matches!(v.revert_reconciling(&r_move2.undo[0]), Err(VkError::Conflict(_))));
    assert_eq!(v.read_utf8_strict("00-Inbox/MoveR.md").unwrap().as_deref(), Some("modifie dans inbox"));
}
