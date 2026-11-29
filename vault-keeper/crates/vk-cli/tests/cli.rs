//! Scénario complet via le binaire `vk`, isolé (VK_HOME temporaire, trousseau
//! en mémoire, aucun fournisseur réseau : `llm_mode = none`).
#![allow(clippy::disallowed_methods)]

use std::path::Path;
use std::process::Command;

fn vk(home: &Path, args: &[&str], stdin: Option<&str>) -> (bool, String) {
    use std::io::Write;
    let mut c = Command::new(env!("CARGO_BIN_EXE_vk"));
    c.args(args).env("VK_HOME", home).env("VK_SECRETS", "memory").env_remove("VK_CHILD");
    c.stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    let mut ch = c.spawn().unwrap();
    if let Some(s) = stdin {
        ch.stdin.take().unwrap().write_all(s.as_bytes()).unwrap();
    } else {
        drop(ch.stdin.take());
    }
    let o = ch.wait_with_output().unwrap();
    (o.status.success(), format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)))
}

#[test]
fn kb_import_dry_run_leaves_data_directory_absent() {
    let directory = tempfile::tempdir().unwrap();
    let home = directory.path().join("not-created");
    let source = directory.path().join("kb.json");
    std::fs::write(&source, "{}").unwrap();
    let (ok, output) = vk(&home, &["import-kb-config", source.to_str().unwrap(), "--dry-run"], None);
    assert!(ok, "{output}");
    assert!(!home.exists());
}

#[test]
fn onboarding_drop_review_undo() {
    let d = tempfile::tempdir().unwrap();
    let home = d.path().join("home");
    let vault = d.path().join("Coffre");
    let answers = d.path().join("answers.json");
    std::fs::write(
        &answers,
        serde_json::json!({
            "vault_path": vault.display().to_string(),
            "usage": ["cours", "perso"],
            "structure": ["keep"],
            "llm_mode": ["none"],
            "automation": ["review"],
            "custom_needs": "Je veux importer des fichiers .epub"
        })
        .to_string(),
    )
    .unwrap();
    let (ok, o) = vk(&home, &["init", "--answers", answers.to_str().unwrap()], None);
    assert!(ok, "{o}");
    assert!(home.join("config/CUSTOM_NEEDS.md").exists());
    let (ok, o) = vk(&home, &["profile", "validate"], None);
    assert!(ok, "{o}");

    // « où irait ce fichier ? »
    let (_, o) = vk(&home, &["route-test", "facture-edf.pdf"], None);
    assert!(o.contains("21-Administratif"), "{o}");

    let f = d.path().join("chapitre-1.md");
    std::fs::write(&f, "# Chapitre 1\nLes groupes.").unwrap();
    let (ok, o) = vk(&home, &["add", f.to_str().unwrap()], None);
    assert!(ok && o.starts_with('+'), "{o}");
    let job = o.split_whitespace().nth(1).unwrap().to_string();
    let (ok, _) = vk(&home, &["run"], None);
    assert!(ok);
    let (_, o) = vk(&home, &["--json", "review", "list"], None);
    assert!(o.contains(&job), "{o}");
    let (_, o) = vk(&home, &["review", "show", &job], None);
    assert!(o.contains("01-Cours/Chapitre 1.md"), "règle « chapitre » → 01-Cours : {o}");
    let (ok, o) = vk(&home, &["review", "approve", &job], None);
    assert!(ok && o.contains("applied"), "{o}");
    assert!(vault.join("01-Cours/Chapitre 1.md").exists());

    let (ok, o) = vk(&home, &["undo", &job], None);
    assert!(ok, "{o}");
    assert!(!vault.join("01-Cours/Chapitre 1.md").exists());

    // hook : texte sur stdin
    let (ok, o) = vk(&home, &["text", "--title", "Récap session"], Some("Décision : utiliser Rust."));
    assert!(ok && o.starts_with('+'), "{o}");

    // aucun appel réseau n'a eu lieu
    let (_, o) = vk(&home, &["--json", "audit"], None);
    assert_eq!(o.trim(), "[]");
    let (ok, o) = vk(&home, &["--json", "status"], None);
    assert!(ok && o.contains("\"allowed_hosts\": []"), "{o}");
}

#[test]
fn secrets_never_echoed_and_profile_export_has_no_key() {
    let d = tempfile::tempdir().unwrap();
    let home = d.path().join("home");
    std::fs::create_dir_all(home.join("config")).unwrap();
    std::fs::write(
        home.join("config/profile.toml"),
        "version = 1\n[[vaults]]\nid='main'\npath='/tmp/vk-test-vault'\n[[providers]]\nid='anthropic'\nkind='api'\nflavor='anthropic'\nmodel_fast='m'\n",
    )
    .unwrap();
    let (ok, o) = vk(&home, &["secrets", "set", "anthropic"], Some("sk-ant-test-0123456789abcdefghijklmnop\n"));
    assert!(ok, "{o}");
    assert!(!o.contains("sk-ant"), "clé affichée : {o}");
    let exp = d.path().join("export.toml");
    let (ok, _) = vk(&home, &["profile", "export", exp.to_str().unwrap()], None);
    assert!(ok);
    assert!(!std::fs::read_to_string(&exp).unwrap().contains("sk-ant"));
    let (ok, _) = vk(&home, &["secrets", "set", "inconnu"], Some("x\n"));
    assert!(!ok, "fournisseur non déclaré refusé");
}

#[test]
fn recursion_guard_for_hooks() {
    let d = tempfile::tempdir().unwrap();
    let mut c = Command::new(env!("CARGO_BIN_EXE_vk"));
    let o = c.args(["text", "--title", "x"]).env("VK_HOME", d.path()).env("VK_CHILD", "1").output().unwrap();
    assert!(o.status.success());
    assert!(!d.path().join("data/vk.sqlite").exists(), "appel depuis un agent enfant ignoré");
}

/// Les hooks ne doivent jamais renvoyer 2 sur une erreur d'usage clap (dérive de drapeaux) :
/// `guard` ignore tout argument inconnu, `capture/context --hook` sortent en 0.
#[test]
fn hooks_robustes_aux_erreurs_d_usage() {
    let d = tempfile::tempdir().unwrap();
    let lance = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_vk"))
            .args(args)
            .env("VK_HOME", d.path())
            .env("VK_SECRETS", "memory")
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap()
            .status
            .code()
    };
    assert_eq!(lance(&["guard", "--drapeau-inconnu"]), Some(0));
    assert_eq!(lance(&["capture", "--hook", "--drapeau-inconnu"]), Some(0));
    assert_eq!(lance(&["context", "--hook", "--drapeau-inconnu"]), Some(0));
    // Hors hook, une erreur d'usage reste une vraie erreur.
    assert_eq!(lance(&["status", "--drapeau-inconnu"]), Some(2));
}

#[test]
fn retry_exige_un_job_ou_le_drapeau_failed() {
    let d = tempfile::tempdir().unwrap();
    let home = d.path().join("home");
    let answers = d.path().join("answers.json");
    std::fs::write(
        &answers,
        serde_json::json!({
            "vault_path": d.path().join("Coffre").display().to_string(),
            "usage": ["perso"], "structure": ["keep"], "llm_mode": ["none"], "automation": ["review"]
        })
        .to_string(),
    )
    .unwrap();
    let (ok, o) = vk(&home, &["init", "--answers", answers.to_str().unwrap()], None);
    assert!(ok, "{o}");
    let (ok, o) = vk(&home, &["retry"], None);
    assert!(!ok && o.contains("--failed"), "{o}");
    let (ok, o) = vk(&home, &["retry", "--failed"], None);
    assert!(ok && o.contains("0 jobs relancés"), "{o}");
    let (ok, _) = vk(&home, &["retry", "abc", "--failed"], None);
    assert!(!ok, "job et --failed sont exclusifs");
}
