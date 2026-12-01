//! `vk capture --hook` (jamais d'échec) et `vk context`, via le binaire, isolés (VK_HOME temporaire).
#![allow(clippy::disallowed_methods)]

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

fn vk(home: &Path, args: &[&str], stdin: &str) -> (Option<i32>, String, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_vk"))
        .args(args)
        .env("VK_HOME", home)
        .env("VK_SECRETS", "memory")
        .env_remove("VK_CHILD")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    c.stdin.take().unwrap().write_all(stdin.as_bytes()).unwrap();
    let o = c.wait_with_output().unwrap();
    (o.status.code(), String::from_utf8_lossy(&o.stdout).into_owned(), String::from_utf8_lossy(&o.stderr).into_owned())
}

fn setup(d: &Path) -> (std::path::PathBuf, std::path::PathBuf) {
    let home = d.join("home");
    let vault = d.join("Mem");
    std::fs::create_dir_all(vault.join("01-Projets")).unwrap();
    std::fs::create_dir_all(home.join("config")).unwrap();
    std::fs::write(
        home.join("config/profile.toml"),
        format!("version = 1\n[[vaults]]\nid='mem'\npath='{}'\n[vaults.folders.\"01-Projets\"]\n[capture]\nvault='mem'\n", vault.display()),
    )
    .unwrap();
    (home, vault)
}

#[test]
fn hook_never_fails_loudly() {
    let d = tempfile::tempdir().unwrap();
    let (home, _) = setup(d.path());
    for input in ["", "pas du json", "{}", r#"{"transcript_path":"/n/existe/pas.jsonl","session_id":"s"}"#] {
        let (code, _, err) = vk(&home, &["capture", "--hook"], input);
        assert_eq!(code, Some(0), "stdin={input:?} : {err}");
    }
    let t = d.path().join("t.jsonl");
    std::fs::write(&t, "{\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\"salut\"}}\n").unwrap();
    // JSON construit par serde : les chemins Windows (`C:\\…`) doivent être échappés.
    let input = serde_json::json!({"transcript_path": t, "session_id": "s", "cwd": "/x", "hook_event_name": "Stop"}).to_string();
    let (code, out, err) = vk(&home, &["capture", "--hook"], &input);
    assert_eq!(code, Some(0), "{err}");
    assert!(out.contains("seuil non atteint"), "{out}{err}");
    // Hors hook : un transcript manquant est une vraie erreur.
    let (code, _, _) = vk(&home, &["capture"], "");
    assert_ne!(code, Some(0));
}

#[test]
fn context_reads_project_note_or_tracking_files() {
    let d = tempfile::tempdir().unwrap();
    let (home, vault) = setup(d.path());
    // Sans fiche projet dans le coffre : fichiers de suivi du dossier courant. (Le nom de
    // projet affiché dépend de l'OS : le dossier temporaire n'est « éphémère » que sous /tmp.)
    let work = d.path().join("work");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(work.join("task_plan.md"), "# Plan du jour\nsuite\n").unwrap();
    let (code, out, _) = vk(&home, &["context", "--cwd", work.to_str().unwrap()], "");
    assert_eq!(code, Some(0));
    assert!(out.contains("=== MÉMOIRE (projet: ") && out.contains("[task_plan.md] # Plan du jour"), "{out}");
    assert!(out.contains("vk search"));

    // Dans un dépôt git : fiche projet du coffre (frontmatter retiré).
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = manifest.ancestors().find(|a| a.join(".git").exists()).unwrap();
    let name = root.file_name().unwrap().to_str().unwrap().to_string();
    std::fs::write(vault.join(format!("01-Projets/{name}.md")), "---\ntitle: P\n---\n# Fiche\nContrainte importante\n").unwrap();
    let (_, out, _) = vk(&home, &["context", "--hook"], &serde_json::json!({"cwd": manifest}).to_string());
    assert!(out.contains(&format!("(projet: {name})")) && out.contains("Contrainte importante") && !out.contains("title: P"), "{out}");
    let (code, _, _) = vk(&home, &["context", "--hook"], "n'importe quoi");
    assert_eq!(code, Some(0));
}

#[test]
fn codex_hook_and_doctor_surface_diagnostics_storage_and_updates_notice() {
    let d = tempfile::tempdir().unwrap();
    let (home, vault) = setup(d.path());
    std::fs::write(
        home.join("config/profile.toml"),
        format!(
            "version = 2\n[app]\nupdates = true\n[[vaults]]\nid='mem'\npath='{}'\n[vaults.folders.\"01-Projets\"]\n[capture]\nvault='mem'\n",
            vault.display()
        ),
    )
    .unwrap();

    // 1. Codex rollout Stop -> 1 job en file, status=queued.
    let rollout = d.path().join("codex-rollout.jsonl");
    let codex_jsonl = [
        serde_json::json!({"type":"session_meta","payload":{"id":"codex-1","cwd":"/home/u/mon-projet"}}).to_string(),
        serde_json::json!({"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"Corrige le parser Codex."}]}}).to_string(),
        serde_json::json!({"type":"response_item","payload":{"type":"function_call","name":"exec_command","arguments":"{\"cmd\":\"cargo test\"}"}}).to_string(),
        serde_json::json!({"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Fait."}]}}).to_string(),
        serde_json::json!({"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"Ajoute les diagnostics locaux."}]}}).to_string(),
        serde_json::json!({"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"Vérifie doctor."}]}}).to_string(),
    ]
    .join("\n")
        + "\n";
    std::fs::write(&rollout, codex_jsonl).unwrap();
    let codex_env =
        serde_json::json!({"rollout_path": rollout, "event": "Stop", "thread_id": "t-codex", "workspace": "/home/u/mon-projet"})
            .to_string();
    let (code, _, err) = vk(&home, &["capture", "--hook", "--client", "codex"], &codex_env);
    assert_eq!(code, Some(0), "{err}");

    // 2. Format JSONL inconnu -> exit 0, status=unknown_transcript_format, 0 job supplémentaire.
    let unknown = d.path().join("unknown.jsonl");
    std::fs::write(&unknown, "{\"weird\":\"value\",\"secret\":\"NE_DOIT_PAS_FUITER\"}\n").unwrap();
    let unknown_env = serde_json::json!({"rollout_path": unknown, "event": "Stop"}).to_string();
    let (code, _, _) = vk(&home, &["capture", "--hook", "--client", "codex"], &unknown_env);
    assert_eq!(code, Some(0));

    let diag = std::fs::read_to_string(home.join("hook-diagnostics.log")).unwrap();
    assert!(diag.contains("client=codex event=Stop status=queued"), "{diag}");
    assert!(diag.contains("client=codex event=Stop status=unknown_transcript_format"), "{diag}");
    assert!(!diag.contains("NE_DOIT_PAS_FUITER"), "{diag}");

    // 3. `vk doctor` affiche le stockage SQLite (VK-06), la notice app.updates (VK-64) et le résumé des incidents hooks (VK-62).
    let (code, out, err) = vk(&home, &["doctor"], "");
    assert_eq!(code, Some(0), "{out}{err}");
    assert!(out.contains("stockage SQLite : pages="), "{out}");
    assert!(out.contains("freelist=") && out.contains("auto_vacuum="), "{out}");
    assert!(out.contains("app.updates = true") && out.contains("GitHub Releases"), "{out}");
    assert!(out.contains("diagnostics hooks : 1 incident(s) récent(s)") && out.contains("unknown_transcript_format=1"), "{out}");

    // 4. `vk doctor --bundle` inclut aussi storage_stats, app_updates_notice et hook_diagnostics.
    let (code, bundle_out, err) = vk(&home, &["doctor", "--bundle"], "");
    assert_eq!(code, Some(0), "{bundle_out}{err}");
    let v: serde_json::Value = serde_json::from_str(&bundle_out).unwrap();
    assert!(v["storage_stats"]["page_count"].as_u64().unwrap_or(0) > 0);
    assert!(v["app_updates_notice"].as_str().unwrap().contains("GitHub Releases"));
    assert_eq!(v["hook_diagnostics"]["failure_count"].as_u64(), Some(1));
}
