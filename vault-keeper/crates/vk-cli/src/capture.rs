//! `vk capture` (hooks Stop / PreCompact / SessionEnd) et `vk context` (SessionStart).
//! Ports de `kb/hook.py` : `handle_checkpoint` et `handle_session_start`.
//!
//! Mode `--hook` : JSON de Claude Code ou Codex sur stdin, **jamais d'échec bruyant** (code 0,
//! message sur stderr + diagnostic local borné sans contenu de conversation) pour ne jamais gêner
//! l'agent. `context` est en lecture seule.

use anyhow::{bail, Result};
use clap::Args;
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::{IsTerminal, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};
use vk_config::AppPaths;
use vk_engine::{capture::CaptureRequest, Engine};
use vk_ingest::capture::{parse_transcript_detailed, TranscriptFormat};

/// Nombre maximal de lignes conservées dans `<vk_home>/hook-diagnostics.log`.
pub const HOOK_DIAG_MAX_LINES: usize = 200;
const HOOK_DIAG_MAX_BYTES: u64 = 64 * 1024;
const HOOK_DIAG_MAX_DETAIL_CHARS: usize = 120;

#[derive(Args, Debug, Clone)]
pub struct CaptureArgs {
    /// Transcript JSONL de la session (requis hors `--hook`).
    pub transcript: Option<PathBuf>,
    /// Client émetteur du hook (`claude` ou `codex` ; défaut : auto-détection / `claude`).
    #[arg(long, value_parser = ["claude", "codex"])]
    pub client: Option<String>,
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
    /// Lit le JSON du hook Claude Code ou Codex sur stdin ; n'échoue jamais.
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

/// Résumé des anomalies de `<vk_home>/hook-diagnostics.log` (statuts autres que `queued` / `skipped`).
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct HookDiagSummary {
    pub path: PathBuf,
    pub total_lines: usize,
    pub failure_count: usize,
    pub by_status: BTreeMap<String, usize>,
}

#[derive(Debug, Clone)]
pub struct ParsedHookEnvelope {
    pub req: CaptureRequest,
    pub client: String,
    pub client_explicit: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HookEnvelopeError {
    InvalidEnvelope { client: String, event: String },
    MissingTranscriptPath { client: String, event: String },
}

impl HookEnvelopeError {
    fn message(&self) -> &'static str {
        match self {
            Self::InvalidEnvelope { .. } => "entrée du hook invalide ou vide : rien à capturer",
            Self::MissingTranscriptPath { .. } => "transcript_path absent : rien à capturer",
        }
    }
}

enum TranscriptCheck {
    Ok(Option<TranscriptFormat>),
    UnknownFormat,
}

/// Chemin du journal de diagnostics locaux (`<vk_home>/hook-diagnostics.log`).
pub fn hook_diagnostics_path(paths: &AppPaths) -> PathBuf {
    paths.logs_dir.parent().unwrap_or(&paths.logs_dir).join("hook-diagnostics.log")
}

fn diag_redactor() -> &'static vk_ingest::redact::Redactor {
    static REDACTOR: OnceLock<vk_ingest::redact::Redactor> = OnceLock::new();
    REDACTOR.get_or_init(|| vk_ingest::redact::Redactor::new(&[], false))
}

fn sanitize_token(raw: &str, max_len: usize, fallback: &str) -> String {
    let cleaned: String = raw.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')).take(max_len).collect();
    if cleaned.is_empty() {
        fallback.to_string()
    } else {
        cleaned
    }
}

fn sanitize_detail(raw: &str) -> String {
    let scrubbed = diag_redactor().scrub(raw);
    let single_line: String = scrubbed.chars().map(|c| if c.is_control() || c.is_whitespace() { ' ' } else { c }).collect();
    let collapsed = single_line.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed.chars().take(HOOK_DIAG_MAX_DETAIL_CHARS).collect()
}

/// Ajoute une ligne sanitisée dans `<vk_home>/hook-diagnostics.log` (borné à 200 lignes).
/// Ne journalise jamais stdin, le contenu d'un transcript, un extrait de fichier ni un secret.
pub fn record_hook_diag(paths: &AppPaths, client: &str, event: &str, status: &str, detail: Option<&str>) {
    let log_path = hook_diagnostics_path(paths);
    let ts = vk_types::now_iso();
    let c = sanitize_token(client, 24, "unknown");
    let e = sanitize_token(event, 32, "unknown");
    let s = sanitize_token(status, 40, "unknown");
    let line = match detail.map(sanitize_detail).filter(|d| !d.is_empty()) {
        Some(d) => format!("{ts} client={c} event={e} status={s} detail={d}"),
        None => format!("{ts} client={c} event={e} status={s}"),
    };
    let existing: Vec<String> =
        std::fs::read_to_string(&log_path).map(|content| content.lines().map(String::from).collect()).unwrap_or_default();
    if existing.len() >= HOOK_DIAG_MAX_LINES {
        let keep_from = existing.len() + 1 - HOOK_DIAG_MAX_LINES;
        let mut kept: Vec<String> = existing.into_iter().skip(keep_from).collect();
        kept.push(line);
        vk_queue::append_rotating_log(&log_path, 0, &kept.join("\n"));
    } else {
        vk_queue::append_rotating_log(&log_path, HOOK_DIAG_MAX_BYTES, &line);
    }
}

/// Lit `<vk_home>/hook-diagnostics.log` s'il existe et compte les lignes d'anomalie
/// (tout statut différent de `queued` et `skipped`).
pub fn summarize_hook_diagnostics(paths: &AppPaths) -> Option<HookDiagSummary> {
    let path = hook_diagnostics_path(paths);
    let raw = std::fs::read_to_string(&path).ok()?;
    let mut summary = HookDiagSummary { path, ..Default::default() };
    for line in raw.lines() {
        if line.trim().is_empty() {
            continue;
        }
        summary.total_lines += 1;
        if let Some(status) = line.split_whitespace().find_map(|tok| tok.strip_prefix("status=")) {
            if !status.is_empty() && !matches!(status, "queued" | "skipped") {
                summary.failure_count += 1;
                *summary.by_status.entry(status.to_string()).or_default() += 1;
            }
        }
    }
    Some(summary)
}

/// Lit stdin sauf s'il est interactif.
fn read_stdin() -> String {
    let mut s = String::new();
    if !std::io::stdin().is_terminal() {
        let _ = std::io::stdin().read_to_string(&mut s);
    }
    s
}

fn first_str(v: &Value, keys: &[&str]) -> String {
    for k in keys {
        if let Some(s) = v.get(*k).and_then(Value::as_str) {
            if !s.trim().is_empty() {
                return s.to_string();
            }
        }
    }
    String::new()
}

fn normalize_client(raw: Option<&str>) -> Option<&'static str> {
    match raw.map(str::trim) {
        Some("claude") => Some("claude"),
        Some("codex") => Some("codex"),
        _ => None,
    }
}

fn detect_client_from_envelope(v: &Value) -> Option<&'static str> {
    if v.get("rollout_path").is_some()
        || v.get("thread_id").is_some()
        || v.get("rollout_id").is_some()
        || v.get("workspace").is_some()
        || (v.get("event").is_some() && v.get("hook_event_name").is_none())
    {
        Some("codex")
    } else if v.get("hook_event_name").is_some() || v.get("transcript_path").is_some() {
        Some("claude")
    } else {
        None
    }
}

/// Requête de capture depuis le JSON d'un hook (Claude Code ou Codex).
pub fn request_from_hook(stdin: &str, a: &CaptureArgs) -> std::result::Result<ParsedHookEnvelope, HookEnvelopeError> {
    let explicit_client = normalize_client(a.client.as_deref());
    let fallback_event = a.event.clone().unwrap_or_else(|| "Stop".into());
    let v: Value = match serde_json::from_str::<Value>(stdin.trim()) {
        Ok(v) if v.is_object() => v,
        _ => {
            return Err(HookEnvelopeError::InvalidEnvelope {
                client: explicit_client.unwrap_or("claude").to_string(),
                event: fallback_event,
            });
        }
    };
    let client = explicit_client.or_else(|| detect_client_from_envelope(&v)).unwrap_or("claude").to_string();
    let event_keys: &[&str] = if client == "codex" { &["event", "hook_event_name"] } else { &["hook_event_name", "event"] };
    let event = a.event.clone().unwrap_or_else(|| {
        let e = first_str(&v, event_keys);
        if e.is_empty() {
            "Stop".into()
        } else {
            e
        }
    });
    let path_keys: &[&str] =
        if client == "codex" { &["rollout_path", "transcript_path", "path"] } else { &["transcript_path", "rollout_path", "path"] };
    let path = first_str(&v, path_keys);
    if path.is_empty() {
        return Err(HookEnvelopeError::MissingTranscriptPath { client, event });
    }
    let session_id = a.session.clone().unwrap_or_else(|| first_str(&v, &["session_id", "thread_id", "rollout_id"]));
    let cwd = a.cwd.clone().unwrap_or_else(|| first_str(&v, &["cwd", "workspace"]));
    Ok(ParsedHookEnvelope {
        req: CaptureRequest { event, transcript_path: PathBuf::from(path), session_id, cwd, force_recap: a.recap },
        client,
        client_explicit: explicit_client.is_some(),
    })
}

fn check_transcript_format(path: &Path) -> TranscriptCheck {
    let Ok(meta) = std::fs::metadata(path) else {
        return TranscriptCheck::Ok(None);
    };
    if !meta.is_file() || meta.len() > vk_engine::capture::MAX_TRANSCRIPT_BYTES {
        return TranscriptCheck::Ok(None);
    }
    let mut bytes = Vec::new();
    if std::fs::File::open(path).and_then(|f| f.take(vk_engine::capture::MAX_TRANSCRIPT_BYTES + 1).read_to_end(&mut bytes)).is_err() {
        return TranscriptCheck::Ok(None);
    }
    let text = String::from_utf8_lossy(&bytes);
    let parsed = parse_transcript_detailed(&text);
    if parsed.non_empty_lines > 0 && parsed.format == TranscriptFormat::Unknown {
        TranscriptCheck::UnknownFormat
    } else {
        TranscriptCheck::Ok(Some(parsed.format))
    }
}

fn skip_reason_code(message: &str) -> &'static str {
    if message.contains("VK_CHILD") {
        "child_process"
    } else if message.contains("volumineux") {
        "transcript_too_large"
    } else if message.contains("seuil") {
        "below_threshold"
    } else {
        "capture_inactive"
    }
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
    let req = request_from_args(a)?;
    if matches!(check_transcript_format(&req.transcript_path), TranscriptCheck::UnknownFormat) {
        let client = normalize_client(a.client.as_deref()).unwrap_or("claude");
        record_hook_diag(&e.paths, client, &req.event, "unknown_transcript_format", Some("no_recognized_records"));
        bail!("format de transcript inconnu (aucun enregistrement Claude Code ou Codex reconnu)");
    }
    do_capture(e, json, &req, a.now)
}

fn run_capture_hook_with_io<F>(paths: &AppPaths, stdin: &str, json: bool, a: &CaptureArgs, env_client: Option<&str>, open_engine: F) -> i32
where
    F: FnOnce() -> Result<Arc<Engine>>,
{
    let mut effective_args = a.clone();
    if effective_args.client.is_none() {
        effective_args.client = normalize_client(env_client).map(String::from);
    }
    let parsed = match request_from_hook(stdin, &effective_args) {
        Ok(p) => p,
        Err(err) => {
            match &err {
                HookEnvelopeError::InvalidEnvelope { client, event } => {
                    record_hook_diag(paths, client, event, "invalid_envelope", None);
                }
                HookEnvelopeError::MissingTranscriptPath { client, event } => {
                    record_hook_diag(paths, client, event, "missing_transcript_path", None);
                }
            }
            eprintln!("vk capture : {}", err.message());
            return 0;
        }
    };

    let mut client = parsed.client;
    match check_transcript_format(&parsed.req.transcript_path) {
        TranscriptCheck::UnknownFormat => {
            record_hook_diag(paths, &client, &parsed.req.event, "unknown_transcript_format", Some("no_recognized_records"));
            eprintln!("vk capture : format de transcript inconnu (aucun enregistrement Claude Code ou Codex reconnu)");
            return 0;
        }
        TranscriptCheck::Ok(Some(TranscriptFormat::CodexRollout)) if !parsed.client_explicit => {
            client = "codex".to_string();
        }
        TranscriptCheck::Ok(Some(TranscriptFormat::ClaudeCode)) if !parsed.client_explicit => {
            client = "claude".to_string();
        }
        TranscriptCheck::Ok(_) => {}
    }

    let engine = match open_engine() {
        Ok(e) => e,
        Err(err) => {
            record_hook_diag(paths, &client, &parsed.req.event, "engine_unavailable", Some("engine_open_failed"));
            eprintln!("vk capture : moteur indisponible ({err:#})");
            return 0;
        }
    };

    match engine.capture(&parsed.req) {
        Ok(report) => {
            if let Some(job_id) = &report.queued {
                if a.now {
                    if let Err(err) = engine.run_until_idle(20) {
                        eprintln!("vk capture : traitement immédiat échoué ({err:#})");
                    }
                }
                record_hook_diag(paths, &client, &parsed.req.event, "queued", Some(job_id));
            } else {
                record_hook_diag(paths, &client, &parsed.req.event, "skipped", Some(skip_reason_code(&report.message)));
            }
            crate::out(json, &report, || println!("{}", report.message));
        }
        Err(err) => {
            record_hook_diag(paths, &client, &parsed.req.event, "engine_unavailable", Some(err.code()));
            eprintln!("vk capture : {err:#}");
        }
    }
    0
}

/// Mode hook : toujours code 0.
pub fn run_capture_hook(json: bool, a: &CaptureArgs) -> i32 {
    // Anti-boucle : un agent lancé par Vault Keeper ne déclenche pas de capture.
    if std::env::var_os("VK_CHILD").is_some() {
        return 0;
    }
    let paths = match AppPaths::resolve() {
        Ok(p) => p,
        Err(err) => {
            eprintln!("vk capture : {err}");
            return 0;
        }
    };
    let stdin = read_stdin();
    let env_client = std::env::var("VK_HOOK_CLIENT").ok();
    run_capture_hook_with_io(&paths, &stdin, json, a, env_client.as_deref(), || crate::engine_for(paths.clone()))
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
            let c = first_str(&v, &["cwd", "workspace"]);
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
    #![allow(clippy::disallowed_methods)]
    use super::*;

    fn hook_args(client: Option<&str>) -> CaptureArgs {
        CaptureArgs {
            transcript: None,
            client: client.map(String::from),
            event: None,
            session: None,
            cwd: None,
            recap: false,
            now: false,
            hook: true,
        }
    }

    fn setup_vk_home(root: &Path) -> (AppPaths, PathBuf) {
        let vk_home = root.join("vk-home");
        let vault = root.join("Mem");
        std::fs::create_dir_all(vault.join("01-Projets")).unwrap();
        let paths = AppPaths::under(&vk_home);
        paths.ensure().unwrap();
        let profile = format!(
            "version = 2\n[[vaults]]\nid = 'mem'\npath = '{}'\n[vaults.folders.\"01-Projets\"]\n[capture]\nvault = 'mem'\n",
            vault.display()
        );
        std::fs::write(paths.profile(), profile).unwrap();
        (paths, vault)
    }

    fn open_test_engine(paths: &AppPaths) -> Result<Arc<Engine>> {
        let secrets: Arc<dyn vk_secrets::SecretStore> = Arc::new(vk_secrets::MemoryStore::default());
        Ok(Engine::open(paths.clone(), crate::presets_dir(), secrets)?)
    }

    fn claude_fixture_jsonl() -> String {
        [
            serde_json::json!({"type":"user","message":{"role":"user","content":"Analyse le verrou SQLite de la file."}}).to_string(),
            serde_json::json!({"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Je vérifie le mode WAL et busy_timeout."}]}}).to_string(),
            serde_json::json!({"type":"user","message":{"role":"user","content":"Ajoute un test de concurrence."}}).to_string(),
            serde_json::json!({"type":"assistant","message":{"role":"assistant","content":[{"type":"text","text":"Test ajouté et vert."}]}}).to_string(),
            serde_json::json!({"type":"user","message":{"role":"user","content":"Parfait, prépare le résumé."}}).to_string(),
        ]
        .join("\n")
            + "\n"
    }

    fn codex_rollout_fixture_jsonl() -> String {
        [
            serde_json::json!({"type":"session_meta","payload":{"id":"codex-sess-1","cwd":"/home/u/mon-projet"}}).to_string(),
            serde_json::json!({"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"Ajoute le support du format rollout Codex."}]}}).to_string(),
            serde_json::json!({"type":"response_item","payload":{"type":"function_call","name":"exec_command","arguments":"{\"cmd\":\"cargo test -p vk-cli\"}"}}).to_string(),
            serde_json::json!({"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Support Codex branché."}]}}).to_string(),
            serde_json::json!({"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"Vérifie aussi les diagnostics sans contenu."}]}}).to_string(),
            serde_json::json!({"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"Journal borné à 200 lignes ajouté."}]}}).to_string(),
            serde_json::json!({"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"Lance clippy et fmt avant de conclure."}]}}).to_string(),
        ]
        .join("\n")
            + "\n"
    }

    #[test]
    fn hook_input_parsing_claude_and_codex_aliases() {
        let a = hook_args(None);
        assert!(matches!(request_from_hook("", &a), Err(HookEnvelopeError::InvalidEnvelope { .. })));
        assert!(matches!(request_from_hook("{pas du json", &a), Err(HookEnvelopeError::InvalidEnvelope { .. })));
        assert!(matches!(request_from_hook("123", &a), Err(HookEnvelopeError::InvalidEnvelope { .. })));
        assert!(matches!(request_from_hook("{}", &a), Err(HookEnvelopeError::MissingTranscriptPath { .. })));

        let r =
            request_from_hook(r#"{"transcript_path":"/t.jsonl","session_id":"s1","cwd":"/p","hook_event_name":"SessionEnd"}"#, &a).unwrap();
        assert_eq!(r.client, "claude");
        assert_eq!((r.req.event.as_str(), r.req.session_id.as_str(), r.req.cwd.as_str()), ("SessionEnd", "s1", "/p"));

        // Aliases Codex : rollout_path, event, thread_id, workspace.
        let codex = request_from_hook(
            r#"{"rollout_path":"/rollout.jsonl","thread_id":"thr-42","workspace":"/repo/app","event":"Stop"}"#,
            &hook_args(Some("codex")),
        )
        .unwrap();
        assert_eq!(codex.client, "codex");
        assert_eq!(codex.req.transcript_path, PathBuf::from("/rollout.jsonl"));
        assert_eq!((codex.req.event.as_str(), codex.req.session_id.as_str(), codex.req.cwd.as_str()), ("Stop", "thr-42", "/repo/app"));

        // Aliases secondaires : path, rollout_id.
        let codex_alt =
            request_from_hook(r#"{"path":"/alt.jsonl","rollout_id":"rol-9","cwd":"/repo/alt","event":"PreCompact"}"#, &a).unwrap();
        assert_eq!(codex_alt.client, "codex");
        assert_eq!(codex_alt.req.transcript_path, PathBuf::from("/alt.jsonl"));
        assert_eq!(
            (codex_alt.req.event.as_str(), codex_alt.req.session_id.as_str(), codex_alt.req.cwd.as_str()),
            ("PreCompact", "rol-9", "/repo/alt")
        );
    }

    #[test]
    fn claude_stop_envelope_queues_one_job_and_logs_queued() {
        let d = tempfile::tempdir().unwrap();
        let (paths, _) = setup_vk_home(d.path());
        let transcript = d.path().join("claude.jsonl");
        std::fs::write(&transcript, claude_fixture_jsonl()).unwrap();

        let stdin = serde_json::json!({
            "transcript_path": transcript,
            "hook_event_name": "Stop",
            "session_id": "claude-s1",
            "cwd": "/home/u/mon-projet"
        })
        .to_string();

        let rc = run_capture_hook_with_io(&paths, &stdin, false, &hook_args(Some("claude")), None, || open_test_engine(&paths));
        assert_eq!(rc, 0);

        let engine = open_test_engine(&paths).unwrap();
        let jobs = engine.queue.list(None, 20).unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].pipeline, "capture");
        let raw = String::from_utf8(engine.queue.get_artifact(&jobs[0].id, "raw").unwrap().unwrap()).unwrap();
        assert!(raw.contains("Analyse le verrou SQLite de la file."));
        assert!(raw.contains("Parfait, prépare le résumé."));

        let diag = std::fs::read_to_string(hook_diagnostics_path(&paths)).unwrap();
        assert!(diag.contains("client=claude event=Stop status=queued"), "{diag}");
        assert!(!diag.contains("Analyse le verrou SQLite"), "{diag}");
    }

    #[test]
    fn codex_stop_envelope_queues_one_job_with_expected_turns() {
        let d = tempfile::tempdir().unwrap();
        let (paths, _) = setup_vk_home(d.path());
        let rollout = d.path().join("rollout.jsonl");
        std::fs::write(&rollout, codex_rollout_fixture_jsonl()).unwrap();

        let stdin = serde_json::json!({
            "rollout_path": rollout,
            "event": "Stop",
            "thread_id": "codex-thread-7",
            "workspace": "/home/u/mon-projet"
        })
        .to_string();

        let rc = run_capture_hook_with_io(&paths, &stdin, false, &hook_args(Some("codex")), None, || open_test_engine(&paths));
        assert_eq!(rc, 0);

        let engine = open_test_engine(&paths).unwrap();
        let jobs = engine.queue.list(None, 20).unwrap();
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].pipeline, "capture");
        let raw = String::from_utf8(engine.queue.get_artifact(&jobs[0].id, "raw").unwrap().unwrap()).unwrap();
        assert!(raw.contains("Ajoute le support du format rollout Codex."), "{raw}");
        assert!(raw.contains("exec_command cargo test -p vk-cli"), "{raw}");
        assert!(raw.contains("Support Codex branché."), "{raw}");
        assert!(raw.contains("Lance clippy et fmt avant de conclure."), "{raw}");

        let diag = std::fs::read_to_string(hook_diagnostics_path(&paths)).unwrap();
        assert!(diag.contains("client=codex event=Stop status=queued"), "{diag}");
        assert!(!diag.contains("Ajoute le support"), "{diag}");
    }

    #[test]
    fn unknown_jsonl_format_logs_distinct_status_creates_zero_jobs_and_exits_zero() {
        let d = tempfile::tempdir().unwrap();
        let (paths, _) = setup_vk_home(d.path());
        let unknown = d.path().join("unknown.jsonl");
        std::fs::write(&unknown, "{\"kind\":\"custom_event\",\"secret_text\":\"CONTENU_PRIVE_UNIQUE\"}\n{\"foo\":\"bar\"}\n").unwrap();

        let stdin = serde_json::json!({
            "rollout_path": unknown,
            "event": "Stop",
            "thread_id": "codex-unknown"
        })
        .to_string();

        let rc = run_capture_hook_with_io(&paths, &stdin, false, &hook_args(Some("codex")), None, || open_test_engine(&paths));
        assert_eq!(rc, 0);

        let engine = open_test_engine(&paths).unwrap();
        assert!(engine.queue.list(None, 20).unwrap().is_empty());

        let diag = std::fs::read_to_string(hook_diagnostics_path(&paths)).unwrap();
        assert!(diag.contains("client=codex event=Stop status=unknown_transcript_format"), "{diag}");
        assert!(!diag.contains("status=skipped"), "{diag}");
        assert!(!diag.contains("status=queued"), "{diag}");
        assert!(!diag.contains("CONTENU_PRIVE_UNIQUE"), "{diag}");
    }

    #[test]
    fn invalid_and_incomplete_envelopes_log_without_stdin_leak_and_exit_zero() {
        let d = tempfile::tempdir().unwrap();
        let (paths, _) = setup_vk_home(d.path());

        let fake_key = format!("sk-{}api03-{}", "ant-", "1".repeat(30));
        let bad_stdin = format!("not-json SECRET_CANARY_ALPHA {fake_key}");
        let rc1 = run_capture_hook_with_io(&paths, &bad_stdin, false, &hook_args(None), None, || open_test_engine(&paths));
        assert_eq!(rc1, 0);

        let incomplete_stdin = r#"{"event":"Stop","thread_id":"t-1","note":"SECRET_CANARY_BETA"}"#;
        let rc2 = run_capture_hook_with_io(&paths, incomplete_stdin, false, &hook_args(None), None, || open_test_engine(&paths));
        assert_eq!(rc2, 0);

        let diag = std::fs::read_to_string(hook_diagnostics_path(&paths)).unwrap();
        assert!(diag.contains("status=invalid_envelope"), "{diag}");
        assert!(diag.contains("client=codex event=Stop status=missing_transcript_path"), "{diag}");
        assert!(!diag.contains("SECRET_CANARY_ALPHA"), "{diag}");
        assert!(!diag.contains("SECRET_CANARY_BETA"), "{diag}");
        assert!(!diag.contains(&fake_key), "{diag}");
    }

    #[test]
    fn unavailable_engine_logs_engine_unavailable_and_exits_zero() {
        let d = tempfile::tempdir().unwrap();
        let (paths, _) = setup_vk_home(d.path());
        let transcript = d.path().join("claude.jsonl");
        std::fs::write(&transcript, claude_fixture_jsonl()).unwrap();

        // Rend la base SQLite corrompue / inutilisable pour simuler une file indisponible.
        std::fs::write(paths.db(), b"not a valid sqlite database").unwrap();

        let stdin = serde_json::json!({
            "transcript_path": transcript,
            "hook_event_name": "Stop",
            "session_id": "s-err",
            "cwd": "/home/u/mon-projet"
        })
        .to_string();

        let rc = run_capture_hook_with_io(&paths, &stdin, false, &hook_args(Some("claude")), None, || open_test_engine(&paths));
        assert_eq!(rc, 0);

        let diag = std::fs::read_to_string(hook_diagnostics_path(&paths)).unwrap();
        assert!(diag.contains("client=claude event=Stop status=engine_unavailable"), "{diag}");
        assert!(!diag.contains("Analyse le verrou SQLite"), "{diag}");
    }

    #[test]
    fn hook_diagnostics_log_is_bounded_to_200_lines_and_summarizes_failures() {
        let d = tempfile::tempdir().unwrap();
        let paths = AppPaths::under(&d.path().join("vk-home"));
        for i in 0..225 {
            let status = if i % 10 == 0 { "engine_unavailable" } else { "queued" };
            record_hook_diag(&paths, "codex", "Stop", status, Some(&format!("entry-{i}\nwith-newline")));
        }
        let log_path = hook_diagnostics_path(&paths);
        let content = std::fs::read_to_string(&log_path).unwrap();
        let lines: Vec<&str> = content.lines().collect();
        assert_eq!(lines.len(), HOOK_DIAG_MAX_LINES);
        assert!(lines.last().unwrap().contains("detail=entry-224 with-newline"));
        assert!(!content.contains("entry-0 "));

        let summary = summarize_hook_diagnostics(&paths).unwrap();
        assert_eq!(summary.total_lines, HOOK_DIAG_MAX_LINES);
        assert_eq!(summary.failure_count, 20);
        assert_eq!(summary.by_status.get("engine_unavailable"), Some(&20));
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
