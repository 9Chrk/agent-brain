//! Test « zéro réseau » (P1) : un proxy espion est déclaré dans TOUTES les
//! variables de proxy ; on exécute un scénario complet sans fournisseur cloud.
//! Le proxy ne doit recevoir aucune connexion et l'audit doit rester vide.
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use std::net::TcpListener;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

#[test]
fn full_scenario_opens_no_connection() {
    let spy = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = spy.local_addr().unwrap().port();
    spy.set_nonblocking(true).unwrap();
    let hits = Arc::new(AtomicUsize::new(0));
    let h = hits.clone();
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let s2 = stop.clone();
    let t = std::thread::spawn(move || {
        while !s2.load(Ordering::SeqCst) {
            if spy.accept().is_ok() {
                h.fetch_add(1, Ordering::SeqCst);
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    });
    let proxy = format!("http://127.0.0.1:{port}");

    let d = tempfile::tempdir().unwrap();
    let home = d.path().join("home");
    let vault = d.path().join("Coffre");
    let answers = d.path().join("a.json");
    std::fs::write(
        &answers,
        serde_json::json!({"vault_path": vault.display().to_string(), "usage": ["dev"], "llm_mode": ["none"], "automation": ["full"]})
            .to_string(),
    )
    .unwrap();
    let f = d.path().join("runbook-redis.md");
    std::fs::write(&f, "# Runbook redis\n<img src=\"https://tracker.example/p.gif\"> voir https://example.com").unwrap();
    let html = d.path().join("page.html");
    std::fs::write(&html, "<html><head><link rel=stylesheet href=https://cdn.example/x.css></head><body><img src=https://evil.example/a.png>texte</body></html>").unwrap();
    let url = d.path().join("lien.url");
    std::fs::write(&url, "https://example.com/page").unwrap();

    let run = |args: &[&str]| {
        let o = Command::new(env!("CARGO_BIN_EXE_vk"))
            .args(args)
            .env("VK_HOME", &home)
            .env("VK_SECRETS", "memory")
            .env_remove("VK_CHILD")
            .env("HTTP_PROXY", &proxy)
            .env("HTTPS_PROXY", &proxy)
            .env("ALL_PROXY", &proxy)
            .env("http_proxy", &proxy)
            .env("https_proxy", &proxy)
            .output()
            .unwrap();
        assert!(o.status.success(), "{args:?} : {}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        String::from_utf8_lossy(&o.stdout).into_owned()
    };
    run(&["init", "--answers", answers.to_str().unwrap()]);
    run(&["add", f.to_str().unwrap(), html.to_str().unwrap(), url.to_str().unwrap()]);
    run(&["run"]);
    run(&["garden"]);
    run(&["lint"]);
    let _ = run(&["doctor"]);
    assert_eq!(run(&["--json", "audit"]).trim(), "[]");
    assert!(vault.join("03-Debug-Runbooks/Runbook redis.md").exists(), "règle runbook appliquée en auto");

    stop.store(true, Ordering::SeqCst);
    t.join().unwrap();
    assert_eq!(hits.load(Ordering::SeqCst), 0, "une connexion sortante a été tentée");
}
