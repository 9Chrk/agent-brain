//! **SEUL** crate autorisé à lancer des sous-process.
//!
//! * [`AgentProvider`] : un agent CLI (claude, codex, gemini, qwen-code, générique)
//!   utilisé comme moteur LLM, dans un bac à sable : outils désactivés,
//!   `cwd` = dossier temporaire vide, environnement réduit à une liste
//!   blanche, timeout, arbre de processus tué à l'annulation. L'agent ne
//!   reçoit **jamais** le chemin du coffre : il rend du JSON, `vk-vault` écrit.
//! * [`tools`] : outils locaux optionnels (OCR `tesseract`, transcription `whisper`).
//! * [`git`] : snapshot / sauvegarde `git` locaux d'un coffre (sans réseau) et, seule exception
//!   opt-in, `git::sync_remote` vers le dépôt de l'utilisateur (ADR 0007).
//!
//! Limite assumée et affichée dans l'UI : l'app ne filtre pas le réseau
//! *de l'agent* (c'est l'agent choisi par l'utilisateur).

#![allow(clippy::disallowed_methods)]

pub mod adapters;
pub mod git;
pub mod tools;

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use vk_types::provider::{CancelToken, Caps, Provider};
use vk_types::{LlmRequest, LlmTask, ProviderKind, Usage, VkError, VkResult};

/// Variables d'environnement transmises à tout sous-process.
pub const BASE_ENV: &[&str] = &[
    "PATH",
    "HOME",
    "USER",
    "LOGNAME",
    "LANG",
    "LC_ALL",
    "TMPDIR",
    "TEMP",
    "TMP",
    "SystemRoot",
    "APPDATA",
    "LOCALAPPDATA",
    "USERPROFILE",
    "XDG_CONFIG_HOME",
    "XDG_DATA_HOME",
];
/// Sortie max lue d'un sous-process.
pub const MAX_STDOUT: usize = 8 * 1024 * 1024;

/// Résultat brut d'un sous-process.
#[derive(Debug, Clone)]
pub struct RunOutput {
    pub status: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub stdout_truncated: bool,
    pub elapsed: Duration,
}

/// Spécification d'exécution sandboxée.
pub struct RunSpec<'a> {
    pub program: &'a Path,
    pub args: Vec<String>,
    pub stdin: Option<String>,
    pub extra_env: &'a [&'a str],
    pub timeout: Duration,
    /// `None` ⇒ dossier temporaire vide créé puis supprimé.
    pub cwd: Option<&'a Path>,
}

fn kill_tree(child: &mut std::process::Child) {
    #[cfg(unix)]
    {
        // Le fils est chef de son groupe (process_group(0)) : on tue tout le groupe.
        // `--` est requis par procps-ng (Linux) pour ne pas traiter `-PGID` comme une option.
        let _ = Command::new("kill").args(["-s", "KILL", "--", &format!("-{}", child.id())]).status();
    }
    #[cfg(windows)]
    {
        let _ = Command::new("taskkill").args(["/T", "/F", "/PID", &child.id().to_string()]).status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// Lance un sous-process dans le bac à sable et attend sa fin (ou timeout / annulation).
pub fn run_sandboxed(spec: RunSpec<'_>, cancel: &CancelToken) -> VkResult<RunOutput> {
    run_sandboxed_with(spec, &[], cancel)
}

/// Comme [`run_sandboxed`], avec des variables d'environnement à valeur **fixe** en plus
/// de la liste blanche (ex. `GIT_TERMINAL_PROMPT=0`).
pub fn run_sandboxed_with(spec: RunSpec<'_>, fixed_env: &[(&str, &str)], cancel: &CancelToken) -> VkResult<RunOutput> {
    run_sandboxed_with_limit(spec, fixed_env, MAX_STDOUT, cancel)
}

pub(crate) fn run_sandboxed_with_limit(
    spec: RunSpec<'_>,
    fixed_env: &[(&str, &str)],
    max_stdout: usize,
    cancel: &CancelToken,
) -> VkResult<RunOutput> {
    let owned_tmp = if spec.cwd.is_none() {
        Some(tempfile::Builder::new().prefix("vk-agent-").tempdir().map_err(|e| VkError::Other(e.to_string()))?)
    } else {
        None
    };
    let cwd =
        spec.cwd.map(Path::to_path_buf).or_else(|| owned_tmp.as_ref().map(|d| d.path().to_path_buf())).unwrap_or_else(std::env::temp_dir);
    let mut cmd = Command::new(spec.program);
    cmd.args(&spec.args).current_dir(&cwd).env_clear().stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    for k in BASE_ENV.iter().chain(spec.extra_env.iter()) {
        if let Ok(v) = std::env::var(k) {
            cmd.env(k, v);
        }
    }
    for (k, v) in fixed_env {
        cmd.env(k, v);
    }
    // Empêche les hooks d'un agent (vk ou legacy kb) de ré-entrer dans Vault Keeper (boucle).
    cmd.env("VK_CHILD", "1");
    cmd.env("KB_CAPTURE_CHILD", "1");
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let started = Instant::now();
    // ETXTBSY (« Text file busy », code 26 sous Linux) : l'exécutable vient d'être écrit et un
    // `fork` concurrent d'un autre thread détient encore brièvement son descripteur d'écriture
    // (jusqu'à son `exec`). Condition transitoire : quelques nouvelles tentatives suffisent.
    let mut attempt = 0;
    let mut child = loop {
        match cmd.spawn() {
            Ok(c) => break c,
            Err(e) if e.raw_os_error() == Some(26) && cfg!(target_os = "linux") && attempt < 10 => {
                attempt += 1;
                std::thread::sleep(Duration::from_millis(20));
            }
            Err(e) => return Err(VkError::Other(format!("{} : {e}", spec.program.display()))),
        }
    };
    if let (Some(input), Some(mut stdin)) = (spec.stdin, child.stdin.take()) {
        std::thread::spawn(move || {
            let _ = stdin.write_all(input.as_bytes());
        });
    } else {
        drop(child.stdin.take());
    }
    let mut out = child.stdout.take().ok_or_else(|| VkError::Other("stdout".into()))?;
    let mut err = child.stderr.take().ok_or_else(|| VkError::Other("stderr".into()))?;
    let t_out = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = (&mut out).take((max_stdout as u64).saturating_add(1)).read_to_end(&mut b);
        let truncated = b.len() > max_stdout;
        if truncated {
            b.truncate(max_stdout);
        }
        drop(out);
        (b, truncated)
    });
    let t_err = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = (&mut err).take(64 * 1024).read_to_end(&mut b);
        b
    });
    let mut status = None;
    let status = loop {
        if status.is_none() {
            status = child.try_wait().map_err(|e| VkError::Other(e.to_string()))?;
        }
        // Des descendants peuvent conserver les pipes après la sortie du fils.
        // La lecture des deux sorties reste soumise au même délai.
        if let Some(st) = status.filter(|_| t_out.is_finished() && t_err.is_finished()) {
            break st.code();
        }
        if cancel.is_cancelled() {
            kill_tree(&mut child);
            drop(owned_tmp);
            return Err(VkError::Cancelled);
        }
        if started.elapsed() > spec.timeout {
            kill_tree(&mut child);
            drop(owned_tmp);
            return Err(VkError::Other(format!("{} : timeout ({} s)", spec.program.display(), spec.timeout.as_secs())));
        }
        std::thread::sleep(Duration::from_millis(30));
    };
    let (stdout_bytes, stdout_truncated) = t_out.join().unwrap_or_default();
    let stdout = String::from_utf8_lossy(&stdout_bytes).into_owned();
    let stderr = String::from_utf8_lossy(&t_err.join().unwrap_or_default()).into_owned();
    drop(owned_tmp);
    Ok(RunOutput { status, stdout, stderr, stdout_truncated, elapsed: started.elapsed() })
}

/// Cherche un exécutable dans le PATH et les emplacements usuels.
pub fn which(name: &str) -> Option<PathBuf> {
    if name.contains('/') || name.contains('\\') {
        let p = PathBuf::from(name);
        return p.is_file().then_some(p);
    }
    let mut dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
    if let Some(h) = std::env::var_os("HOME").map(PathBuf::from) {
        dirs.push(h.join(".local/bin"));
        dirs.push(h.join(".cargo/bin"));
        dirs.push(h.join(".bun/bin"));
        if let Ok(rd) = std::fs::read_dir(h.join(".nvm/versions/node")) {
            let mut v: Vec<PathBuf> = rd.flatten().map(|e| e.path().join("bin")).collect();
            v.sort();
            v.reverse();
            dirs.extend(v);
        }
    }
    dirs.push("/opt/homebrew/bin".into());
    dirs.push("/usr/local/bin".into());
    let exts: &[&str] = if cfg!(windows) { &[".exe", ".cmd", ".bat", ""] } else { &[""] };
    for d in dirs {
        for e in exts {
            let p = d.join(format!("{name}{e}"));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

/// Agents CLI connus détectés sur la machine (pour l'onboarding).
pub fn detect_agents() -> Vec<(String, PathBuf)> {
    ["claude", "codex", "gemini", "qwen"].iter().filter_map(|n| which(n).map(|p| (n.to_string(), p))).collect()
}

#[cfg(target_os = "macos")]
fn sandbox_binary() -> Option<(&'static str, PathBuf)> {
    let sb = PathBuf::from("/usr/bin/sandbox-exec");
    sb.is_file().then_some(("sandbox-exec", sb))
}

#[cfg(target_os = "linux")]
fn sandbox_binary() -> Option<(&'static str, PathBuf)> {
    use std::sync::OnceLock;
    static BWRAP: OnceLock<Option<PathBuf>> = OnceLock::new();
    let bw = BWRAP.get_or_init(|| {
        let bin = which("bwrap")?;
        let args = bwrap_args();
        let ok = run_sandboxed(
            RunSpec {
                program: &bin,
                args: args.into_iter().chain(["--".into(), "/bin/true".into()]).collect(),
                stdin: None,
                extra_env: &[],
                timeout: Duration::from_secs(2),
                cwd: None,
            },
            &CancelToken::new(),
        )
        .is_ok_and(|out| out.status == Some(0));
        ok.then_some(bin)
    });
    bw.as_ref().map(|bin| ("bwrap", bin.clone()))
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn sandbox_binary() -> Option<(&'static str, PathBuf)> {
    None
}

#[cfg(target_os = "linux")]
fn bwrap_args() -> Vec<String> {
    ["--unshare-pid", "--bind", "/", "/", "--dev", "/dev", "--proc", "/proc", "--die-with-parent", "--new-session"]
        .into_iter()
        .map(String::from)
        .collect()
}

/// Mécanisme de protection des chemins disponible pour les fournisseurs agent.
pub fn agent_sandbox_label() -> Option<&'static str> {
    sandbox_binary().map(|(label, _)| label)
}

/// Refuse l'exécution réelle si le confinement des chemins est indisponible.
fn wrap_os_sandbox(program: &Path, args: Vec<String>, denied_paths: &[PathBuf]) -> VkResult<(PathBuf, Vec<String>)> {
    // Les doubles de test ne lisent pas le système hôte.
    #[cfg(test)]
    if denied_paths.is_empty() {
        return Ok((program.to_path_buf(), args));
    }

    let (_label, sandbox) = sandbox_binary()
        .ok_or_else(|| VkError::Config("agent CLI désactivé : sandbox-exec (macOS) ou bubblewrap avec namespaces (Linux) requis".into()))?;
    let mut paths = Vec::new();
    for path in denied_paths {
        let canonical = match path.canonicalize() {
            Ok(path) => path,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(VkError::Config(format!("chemin à protéger {} : {error}", path.display()))),
        };
        let path = canonical.to_str().ok_or_else(|| VkError::Config("chemin à protéger non UTF-8".into()))?;
        paths.push(path.to_owned());
    }
    paths.sort_unstable();
    let mut roots: Vec<String> = Vec::new();
    for path in paths {
        if !roots.iter().any(|root| Path::new(&path).starts_with(root)) {
            roots.push(path);
        }
    }
    #[cfg(target_os = "macos")]
    let mut wrapped = {
        let mut profile = String::from("(version 1)(allow default)");
        for path in &roots {
            let escaped = path.replace('\\', "\\\\").replace('"', "\\\"");
            profile.push_str(&format!("(deny file-read* file-write* (subpath \"{escaped}\"))"));
        }
        vec!["-p".into(), profile]
    };
    #[cfg(target_os = "linux")]
    let mut wrapped = {
        let mut flags = bwrap_args();
        for path in roots {
            if !Path::new(&path).is_dir() {
                return Err(VkError::Config(format!("chemin à protéger : {path} n'est pas un dossier")));
            }
            flags.extend(["--tmpfs".into(), path]);
        }
        flags.push("--".into());
        flags
    };
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    let mut wrapped: Vec<String> = Vec::new();
    wrapped.push(program.to_str().ok_or_else(|| VkError::Config("chemin d'agent CLI non UTF-8".into()))?.to_owned());
    wrapped.extend(args);
    Ok((sandbox, wrapped))
}

/// Agent CLI comme fournisseur LLM.
pub struct AgentProvider {
    pub id: String,
    pub program: PathBuf,
    pub adapter: Box<dyn adapters::AgentAdapter>,
    pub model_fast: Option<String>,
    pub model_smart: Option<String>,
    pub timeout: Duration,
    /// Dossiers rendus illisibles au sous-process (coffres Obsidian, clés SSH/GPG/AWS).
    pub denied_paths: Vec<PathBuf>,
}

impl AgentProvider {
    pub fn from_cfg(cfg: &vk_config_shim::ProviderLike) -> VkResult<Self> {
        let program =
            which(&cfg.command).ok_or_else(|| VkError::Config(format!("{} : commande « {} » introuvable", cfg.id, cfg.command)))?;
        Ok(Self {
            id: cfg.id.clone(),
            program,
            adapter: adapters::by_name(cfg.adapter.as_deref().unwrap_or(&cfg.command)),
            model_fast: cfg.model_fast.clone(),
            model_smart: cfg.model_smart.clone(),
            timeout: Duration::from_secs(cfg.timeout_s.clamp(5, 1800)),
            denied_paths: cfg.denied_paths.clone(),
        })
    }
}

/// Vue minimale d'une config de fournisseur (évite une dépendance à `vk-config`).
pub mod vk_config_shim {
    use std::path::PathBuf;

    #[derive(Debug, Clone)]
    pub struct ProviderLike {
        pub id: String,
        pub command: String,
        pub adapter: Option<String>,
        pub model_fast: Option<String>,
        pub model_smart: Option<String>,
        pub timeout_s: u64,
        pub denied_paths: Vec<PathBuf>,
    }
}

impl Provider for AgentProvider {
    fn id(&self) -> &str {
        &self.id
    }
    fn kind(&self) -> ProviderKind {
        ProviderKind::Agent
    }
    fn caps(&self) -> Caps {
        Caps {
            json_schema: self.adapter.supports_schema(),
            max_context: 200_000,
            local: false,
            measured_usage: self.adapter.reports_usage(),
        }
    }
    fn model_for(&self, req: &LlmRequest) -> String {
        if let Some(m) = req.model.as_ref().filter(|m| !m.is_empty()) {
            return m.clone();
        }
        match req.task {
            LlmTask::Classify => self.model_fast.clone().or_else(|| self.model_smart.clone()),
            _ => self.model_smart.clone().or_else(|| self.model_fast.clone()),
        }
        .unwrap_or_else(|| format!("{} (défaut)", self.adapter.name()))
    }
    fn call_json(&self, req: &LlmRequest, schema: &serde_json::Value, cancel: &CancelToken) -> VkResult<(serde_json::Value, Usage)> {
        if !ProviderKind::Agent.allows(req.sensitivity) {
            return Err(VkError::Sensitivity(format!("{} : un agent CLI ne reçoit pas de contenu secret", self.id)));
        }
        let model = self.model_for(req);
        let explicit_model = req.model.as_ref().filter(|m| !m.is_empty()).or(match req.task {
            LlmTask::Classify => self.model_fast.as_ref().or(self.model_smart.as_ref()),
            _ => self.model_smart.as_ref().or(self.model_fast.as_ref()),
        });
        let inv = self.adapter.invocation(req, schema, explicit_model.map(String::as_str));
        let (prog, args) = wrap_os_sandbox(&self.program, inv.args, &self.denied_paths)?;
        let out = run_sandboxed(
            RunSpec {
                program: &prog,
                args,
                stdin: Some(inv.stdin),
                extra_env: self.adapter.env_passthrough(),
                timeout: self.timeout,
                cwd: None,
            },
            cancel,
        )?;
        let parsed = self.adapter.parse(&out)?;
        let usage = Usage {
            provider: self.id.clone(),
            model,
            input_tokens: parsed
                .input_tokens
                .unwrap_or_else(|| vk_types::estimate_tokens(&req.system) + vk_types::estimate_tokens(&req.prompt)),
            output_tokens: parsed.output_tokens.unwrap_or_else(|| vk_types::estimate_tokens(&parsed.value.to_string())),
            cached_tokens: parsed.cached_tokens.unwrap_or(0),
            cost_estimate: parsed.cost_usd.unwrap_or(0.0),
            measured: parsed.input_tokens.is_some(),
            job_id: req.job_id.clone(),
            at: vk_types::now_iso(),
            latency_ms: out.elapsed.as_millis() as u64,
        };
        Ok((parsed.value, usage))
    }
}

#[cfg(test)]
mod tests;
