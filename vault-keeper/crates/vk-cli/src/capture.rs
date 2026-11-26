//! `vk capture` (hooks Stop / PreCompact / SessionEnd) et `vk context` (SessionStart).
//! Ports de `kb/hook.py` : `handle_checkpoint` et `handle_session_start`.
//!
//! Mode `--hook` : JSON de Claude Code sur stdin, **jamais d'échec bruyant** (code 0,
//! message sur stderr) pour ne jamais gêner l'agent. `context` est en lecture seule.

use anyhow::{bail, Result};
use clap::Args;
use serde_json::Value;
use std::io::{IsTerminal, Read};
use std::path::{Path, PathBuf};
use vk_engine::{capture::CaptureRequest, Engine};

#[derive(Args, Debug, Clone)]
pub struct CaptureArgs {
    /// Transcript JSONL de la session (requis hors `--hook`).
    pub transcript: Option<PathBuf>,
    /// Évènement : Stop (défaut), PreCompact ou SessionEnd.
    #[arg(long)]
    pub event: Option<String>,
    /// Identifiant de session (défaut : nom du fichier).
    #[arg(long)]
    pub session: Option<String>,
    /// Dossier de travail de la session (défaut : dossier courant).
    #[arg(long)]
    pub cwd: Option<String>,
    /// Force un récap de session.
    #[arg(long)]
    pub recap: bool,
    /// Traite aussitôt la file (sinon : mise en file seulement).
    #[arg(long)]
    pub now: bool,
    /// Lit le JSON du hook Claude Code sur stdin ; n'échoue jamais.
    #[arg(long)]
    pub hook: bool,
}

#[derive(Args, Debug, Clone)]
pub struct ContextArgs {
    /// Lit `{"cwd": …}` (hook SessionStart) sur stdin ; n'échoue jamais.
    #[arg(long)]
    pub hook: bool,
    #[arg(long)]
    pub cwd: Option<String>,
}

/// Lit stdin sauf s'il est interactif.
fn read_stdin() -> String {
    let mut s = String::new();
    if !std::io::stdin().is_terminal() {
        let _ = std::io::stdin().read_to_string(&mut s);
    }
    s
}

fn str_of(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}

/// Requête de capture depuis le JSON d'un hook ; `Err(message)` si inexploitable.
pub fn request_from_hook(stdin: &str, a: &CaptureArgs) -> std::result::Result<CaptureRequest, String> {
    let v: Value = serde_json::from_str(stdin.trim()).map_err(|_| "entrée du hook invalide ou vide : rien à capturer".to_string())?;
    let path = str_of(&v, "transcript_path");
    if path.is_empty() {
        return Err("transcript_path absent : rien à capturer".into());
    }
    let event = a.event.clone().unwrap_or_else(|| {
        let e = str_of(&v, "hook_event_name");
        if e.is_empty() {
            "Stop".into()
        } else {
            e
        }
    });
    Ok(CaptureRequest {
        event,
        transcript_path: PathBuf::from(path),
        session_id: a.session.clone().unwrap_or_else(|| str_of(&v, "session_id")),
        cwd: a.cwd.clone().unwrap_or_else(|| str_of(&v, "cwd")),
        force_recap: a.recap,
    })
}

fn request_from_args(a: &CaptureArgs) -> Result<CaptureRequest> {
    let Some(t) = &a.transcript else { bail!("transcript requis (ou --hook)") };
    Ok(CaptureRequest {
        event: a.event.clone().unwrap_or_else(|| "Stop".into()),
        transcript_path: t.clone(),
        session_id: a.session.clone().unwrap_or_default(),
        cwd: a.cwd.clone().unwrap_or_else(|| std::env::current_dir().map(|d| d.display().to_string()).unwrap_or_default()),
        force_recap: a.recap,
    })
}

fn do_capture(e: &Engine, json: bool, req: &CaptureRequest, now: bool) -> Result<()> {
    let r = e.capture(req)?;
    if now && r.queued.is_some() {
        e.run_until_idle(20)?;
    }
    crate::out(json, &r, || println!("{}", r.message));
    Ok(())
}

pub fn cmd_capture(e: &Engine, json: bool, a: &CaptureArgs) -> Result<()> {
    do_capture(e, json, &request_from_args(a)?, a.now)
}

/// Mode hook : toujours code 0.
pub fn run_capture_hook(json: bool, a: &CaptureArgs) -> i32 {
    // Anti-boucle : un agent lancé par Vault Keeper ne déclenche pas de capture.
    if std::env::var_os("VK_CHILD").is_some() {
        return 0;
    }
    let req = match request_from_hook(&read_stdin(), a) {
        Ok(r) => r,
        Err(m) => {
            eprintln!("vk capture : {m}");
            return 0;
        }
    };
    let res = crate::engine().and_then(|e| do_capture(&e, json, &req, a.now));
    if let Err(err) = res {
        eprintln!("vk capture : {err:#}");
    }
    0
}

fn norm(s: &str) -> String {
    let l: String = s.to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
    l.split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-")
}

/// Texte du hook SessionStart (pur, testable).
/// `note` = (nom, contenu) de la fiche projet ; sinon première ligne des fichiers de suivi de `cwd`.
pub fn render_context(project: &str, note: Option<(&str, &str)>, cwd: &Path) -> String {
    let mut lines = vec![format!("=== MÉMOIRE (projet: {}) ===", if project.is_empty() { "aucun" } else { project })];
    if let Some((name, content)) = note {
        let body = strip_frontmatter(content);
        lines.push(format!("--- Fiche projet ({name}) ---"));
        lines.push(body.lines().take(25).collect::<Vec<_>>().join("\n"));
    } else {
        for track in ["task_plan.md", "findings.md", "progress.md"] {
            if let Ok(t) = std::fs::read_to_string(cwd.join(track)) {
                let first: String = t.lines().next().unwrap_or("").trim().chars().take(100).collect();
                lines.push(format!("[{track}] {first}"));
            }
        }
    }
    lines.push("\n> Pour retrouver une décision ou un correctif : utilise `vk search \"<mots-clés>\"`".into());
    lines.join("\n")
}

fn strip_frontmatter(c: &str) -> String {
    let c = c.replace("\r\n", "\n");
    if let Some(rest) = c.strip_prefix("---\n") {
        if let Some(i) = rest.find("\n---") {
            let after = &rest[i + 4..];
            return after.trim_start_matches('\n').trim().to_string();
        }
    }
    c.trim().to_string()
}

pub fn cmd_context(e: &Engine, cwd: &str) -> Result<String> {
    let project = vk_ingest::capture::project_of(cwd);
    let cfg = e.profile().capture;
    let mut note = None;
    if let (Some(vid), false) = (cfg.vault.as_deref(), project.is_empty()) {
        let vault = e.open_vault(vid)?;
        let prefix = format!("{}/", cfg.projects_dir);
        let want = norm(&project);
        let found = vault.iter_notes().into_iter().find(|n| n.strip_prefix(&prefix).is_some_and(|r| !r.contains('/') && norm(r) == want));
        if let Some(n) = found {
            if let Ok(Some(text)) = vault.read(&format!("{n}.md")) {
                let name = n.rsplit('/').next().unwrap_or(&n).to_string();
                note = Some((name, text));
            }
        }
    }
    Ok(render_context(&project, note.as_ref().map(|(a, b)| (a.as_str(), b.as_str())), Path::new(cwd)))
}

fn cwd_or_current(c: Option<&str>) -> String {
    c.map(String::from).unwrap_or_else(|| std::env::current_dir().map(|d| d.display().to_string()).unwrap_or_default())
}

pub fn run_context(a: &ContextArgs, engine: Option<&Engine>) -> Result<()> {
    let mut cwd = cwd_or_current(a.cwd.as_deref());
    if a.hook {
        if let Ok(v) = serde_json::from_str::<Value>(read_stdin().trim()) {
            let c = str_of(&v, "cwd");
            if !c.is_empty() {
                cwd = c;
            }
        }
    }
    let Some(e) = engine else { return Ok(()) };
    println!("{}", cmd_context(e, &cwd)?);
    Ok(())
}

/// Mode hook de `context` : n'échoue jamais.
pub fn run_context_hook(a: &ContextArgs) -> i32 {
    let res = crate::engine().and_then(|e| run_context(a, Some(&e)));
    if let Err(err) = res {
        eprintln!("vk context : {err:#}");
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hook_input_parsing() {
        let a = CaptureArgs { transcript: None, event: None, session: None, cwd: None, recap: false, now: false, hook: true };
        assert!(request_from_hook("", &a).is_err());
        assert!(request_from_hook("{pas du json", &a).is_err());
        assert!(request_from_hook("{}", &a).is_err());
        let r =
            request_from_hook(r#"{"transcript_path":"/t.jsonl","session_id":"s1","cwd":"/p","hook_event_name":"SessionEnd"}"#, &a).unwrap();
        assert_eq!((r.event.as_str(), r.session_id.as_str(), r.cwd.as_str()), ("SessionEnd", "s1", "/p"));
    }

    #[test]
    fn context_rendering() {
        let d = tempfile::tempdir().unwrap();
        let note = "---\ntitle: X\n---\n# X\nligne\n";
        let s = render_context("x", Some(("x.md", note)), d.path());
        assert!(s.starts_with("=== MÉMOIRE (projet: x) ===") && s.contains("# X\nligne") && !s.contains("title: X"));
        assert!(s.contains("vk search"));
    }
}
