//! Adaptateurs d'agents CLI. Ajouter un agent = un `impl AgentAdapter` ici +
//! un cas dans [`by_name`] (voir `docs/extending/add-agent-adapter.md`).

use crate::RunOutput;
use serde_json::Value;
use vk_types::provider::extract_json_object;
use vk_types::{LlmRequest, VkError, VkResult};

pub struct Invocation {
    pub args: Vec<String>,
    pub stdin: String,
}

#[derive(Debug, Clone, Default)]
pub struct Parsed {
    pub value: Value,
    pub input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub cached_tokens: Option<u64>,
    pub cost_usd: Option<f64>,
}

pub trait AgentAdapter: Send + Sync {
    fn name(&self) -> &'static str;
    /// Variables d'environnement propres à l'agent à laisser passer (auth).
    fn env_passthrough(&self) -> &'static [&'static str] {
        &[]
    }
    fn supports_schema(&self) -> bool {
        false
    }
    fn reports_usage(&self) -> bool {
        false
    }
    fn invocation(&self, req: &LlmRequest, schema: &Value, model: Option<&str>) -> Invocation;
    fn parse(&self, out: &RunOutput) -> VkResult<Parsed>;
}

/// Encapsule le document dans une balise à nonce absente du texte brut (anti-évasion `</document>`).
pub use vk_types::provider::{wrap_document, wrap_document_prompt};

/// Prompt complet pour les agents sans schéma natif : consignes + schéma + données.
pub fn wrap_prompt(req: &LlmRequest, schema: &Value) -> String {
    format!(
        "{}\n\nRéponds UNIQUEMENT par un objet JSON conforme à ce schéma, sans texte autour :\n{}\n\n{}",
        req.system,
        serde_json::to_string(schema).unwrap_or_default(),
        wrap_document(&req.prompt)
    )
}

fn claude_error_result(stdout: &str) -> Option<String> {
    let v: Value = serde_json::from_str(stdout.trim()).ok()?;
    if v.get("is_error").and_then(|x| x.as_bool()) != Some(true) {
        return None;
    }
    let r = v.get("result").and_then(|x| x.as_str())?.trim();
    if r.is_empty() {
        return None;
    }
    Some(r.chars().take(300).collect())
}

fn fail_if_bad_status(out: &RunOutput, who: &str) -> VkResult<()> {
    if out.stdout_truncated {
        return Err(VkError::Other("sortie agent tronquée (limite dépassée)".into()));
    }
    if out.status != Some(0) {
        let msg = if who == "claude" { claude_error_result(&out.stdout) } else { None }.unwrap_or_else(|| {
            let err: String = out.stderr.chars().take(300).collect();
            if err.trim().is_empty() {
                out.stdout.trim().chars().take(300).collect()
            } else {
                err
            }
        });
        return Err(VkError::Other(format!("{who} a échoué ({:?}) : {msg}", out.status)));
    }
    Ok(())
}

// ------------------------------------------------------------------ Claude Code

pub struct ClaudeCode;
impl AgentAdapter for ClaudeCode {
    fn name(&self) -> &'static str {
        "claude-code"
    }
    fn env_passthrough(&self) -> &'static [&'static str] {
        &["CLAUDE_CODE_OAUTH_TOKEN", "ANTHROPIC_API_KEY", "CLAUDE_CONFIG_DIR"]
    }
    fn supports_schema(&self) -> bool {
        true
    }
    fn reports_usage(&self) -> bool {
        true
    }
    fn invocation(&self, req: &LlmRequest, schema: &Value, model: Option<&str>) -> Invocation {
        let (system, stdin) = wrap_document_prompt(&req.system, &req.prompt);
        let mut args = vec![
            "-p".into(),
            "--output-format".into(),
            "json".into(),
            "--no-session-persistence".into(),
            // Isolé des hooks utilisateur et des serveurs MCP globaux.
            "--setting-sources".into(),
            "".into(),
            "--strict-mcp-config".into(),
            // Outils désactivés : l'agent ne peut ni lire ni écrire de fichiers, ni lancer de commandes.
            "--tools".into(),
            "".into(),
            "--json-schema".into(),
            serde_json::to_string(schema).unwrap_or_default(),
            "--append-system-prompt".into(),
            system,
        ];
        if let Some(m) = model {
            args.push("--model".into());
            args.push(m.into());
        }
        Invocation { args, stdin }
    }
    fn parse(&self, out: &RunOutput) -> VkResult<Parsed> {
        fail_if_bad_status(out, "claude")?;
        let v: Value =
            serde_json::from_str(out.stdout.trim()).map_err(|e| VkError::InvalidOutput(format!("claude : sortie illisible ({e})")))?;
        if v.get("is_error").and_then(|x| x.as_bool()) == Some(true) {
            let r: String = v.get("result").and_then(|x| x.as_str()).unwrap_or("").chars().take(200).collect();
            return Err(VkError::Other(format!("claude : {r}")));
        }
        let value = match v.get("structured_output") {
            Some(s) if s.is_object() => s.clone(),
            _ => extract_json_object(v.get("result").and_then(|x| x.as_str()).unwrap_or(""))?,
        };
        let u = |p: &str| v.pointer(p).and_then(|x| x.as_u64());
        Ok(Parsed {
            value,
            input_tokens: u("/usage/input_tokens")
                .map(|i| i + u("/usage/cache_creation_input_tokens").unwrap_or(0) + u("/usage/cache_read_input_tokens").unwrap_or(0)),
            output_tokens: u("/usage/output_tokens"),
            cached_tokens: u("/usage/cache_read_input_tokens"),
            cost_usd: v.get("total_cost_usd").and_then(|x| x.as_f64()),
        })
    }
}

// ------------------------------------------------------------------ Codex

pub struct Codex;
impl AgentAdapter for Codex {
    fn name(&self) -> &'static str {
        "codex"
    }
    fn env_passthrough(&self) -> &'static [&'static str] {
        &["OPENAI_API_KEY", "CODEX_HOME"]
    }
    fn invocation(&self, req: &LlmRequest, schema: &Value, model: Option<&str>) -> Invocation {
        // Lecture seule, MCP vidés, pas d'approbation, prompt sur stdin (`-`).
        let mut args: Vec<String> = vec![
            "exec".into(),
            "--skip-git-repo-check".into(),
            "--sandbox".into(),
            "read-only".into(),
            "-c".into(),
            "mcp_servers={}".into(),
        ];
        if let Some(m) = model {
            args.push("--model".into());
            args.push(m.into());
        }
        args.push("-".into());
        Invocation { args, stdin: wrap_prompt(req, schema) }
    }
    fn parse(&self, out: &RunOutput) -> VkResult<Parsed> {
        fail_if_bad_status(out, "codex")?;
        // La réponse finale est en fin de sortie : on parcourt vers l'avant pour extraire
        // les objets JSON racine équilibrés (sans jamais sélectionner un objet imbriqué)
        // et on conserve le DERNIER objet racine valide.
        let value = extract_last_top_level_json_object(&out.stdout).ok_or_else(|| VkError::InvalidOutput("codex : aucun JSON".into()))?;
        Ok(Parsed { value, ..Default::default() })
    }
}

fn find_balanced_object_end(s: &str, start: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut in_str = false;
    let mut esc = false;
    for (rel, c) in s[start..].char_indices() {
        if in_str {
            match (esc, c) {
                (true, _) => esc = false,
                (false, '\\') => esc = true,
                (false, '"') => in_str = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_str = true,
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(start + rel + c.len_utf8());
                }
            }
            _ => {}
        }
    }
    None
}

fn extract_last_top_level_json_object(s: &str) -> Option<Value> {
    let mut last = None;
    let mut pos = 0;
    while let Some(rel) = s[pos..].find('{') {
        let start = pos + rel;
        let next_non_ws = s[start + 1..].chars().find(|c| !c.is_ascii_whitespace());
        if !matches!(next_non_ws, Some('"' | '}')) {
            pos = start + 1;
            continue;
        }
        if let Some(end) = find_balanced_object_end(s, start) {
            if let Ok(v) = serde_json::from_str::<Value>(&s[start..end]) {
                if v.is_object() {
                    last = Some(v);
                    pos = end;
                    continue;
                }
            }
        }
        pos = start + 1;
    }
    last
}

// ------------------------------------------------------------------ Gemini

pub struct Gemini;
impl AgentAdapter for Gemini {
    fn name(&self) -> &'static str {
        "gemini"
    }
    fn env_passthrough(&self) -> &'static [&'static str] {
        &["GEMINI_API_KEY", "GOOGLE_API_KEY", "GOOGLE_CLOUD_PROJECT"]
    }
    fn reports_usage(&self) -> bool {
        true
    }
    fn invocation(&self, req: &LlmRequest, schema: &Value, model: Option<&str>) -> Invocation {
        let mut args: Vec<String> = vec!["--output-format".into(), "json".into(), "--approval-mode".into(), "plan".into()];
        if let Some(m) = model {
            args.push("--model".into());
            args.push(m.into());
        }
        Invocation { args, stdin: wrap_prompt(req, schema) }
    }
    fn parse(&self, out: &RunOutput) -> VkResult<Parsed> {
        fail_if_bad_status(out, "gemini")?;
        let v: Value = extract_json_object(&out.stdout)?;
        let resp = v.get("response").and_then(|r| r.as_str()).map(extract_json_object).transpose()?.unwrap_or(v.clone());
        let sum = |key: &str| -> Option<u64> {
            let models = v.pointer("/stats/models")?.as_object()?;
            Some(models.values().filter_map(|m| m.pointer(&format!("/tokens/{key}")).and_then(|x| x.as_u64())).sum())
        };
        Ok(Parsed {
            value: resp,
            input_tokens: sum("prompt"),
            output_tokens: sum("candidates"),
            cached_tokens: sum("cached"),
            cost_usd: None,
        })
    }
}

// ------------------------------------------------------------------ Qwen Code

/// Qwen Code (`qwen`) est un fork de Gemini CLI : même format de sortie JSON
/// (`response` + `stats`), prompt sur stdin.
///
/// ⚠ Les drapeaux exacts (`--output-format json`, `--approval-mode plan`, `--model`)
/// sont déduits de Gemini CLI et DOIVENT être vérifiés contre un vrai binaire `qwen`
/// (`qwen --help`) avant d'être considérés comme fiables. `--approval-mode plan` vise
/// le mode lecture seule / sans outils ; le bac à sable (`run_sandboxed`) reste la
/// vraie barrière.
pub struct QwenCode;
impl AgentAdapter for QwenCode {
    fn name(&self) -> &'static str {
        "qwen-code"
    }
    fn env_passthrough(&self) -> &'static [&'static str] {
        &["DASHSCOPE_API_KEY", "OPENAI_API_KEY", "OPENAI_BASE_URL", "OPENAI_MODEL"]
    }
    fn reports_usage(&self) -> bool {
        true
    }
    fn invocation(&self, req: &LlmRequest, schema: &Value, model: Option<&str>) -> Invocation {
        let mut args: Vec<String> = vec!["--output-format".into(), "json".into(), "--approval-mode".into(), "plan".into()];
        if let Some(m) = model {
            args.push("--model".into());
            args.push(m.into());
        }
        Invocation { args, stdin: wrap_prompt(req, schema) }
    }
    fn parse(&self, out: &RunOutput) -> VkResult<Parsed> {
        fail_if_bad_status(out, "qwen")?;
        let v: Value = extract_json_object(&out.stdout)?;
        let resp = v.get("response").and_then(|r| r.as_str()).map(extract_json_object).transpose()?.unwrap_or(v.clone());
        let sum = |key: &str| -> Option<u64> {
            let models = v.pointer("/stats/models")?.as_object()?;
            Some(models.values().filter_map(|m| m.pointer(&format!("/tokens/{key}")).and_then(|x| x.as_u64())).sum())
        };
        Ok(Parsed {
            value: resp,
            input_tokens: sum("prompt"),
            output_tokens: sum("candidates"),
            cached_tokens: sum("cached"),
            cost_usd: None,
        })
    }
}

// ------------------------------------------------------------------ Générique

/// N'importe quelle commande qui lit le prompt sur stdin et écrit du JSON sur stdout.
pub struct Generic;
impl AgentAdapter for Generic {
    fn name(&self) -> &'static str {
        "generic"
    }
    fn invocation(&self, req: &LlmRequest, schema: &Value, _model: Option<&str>) -> Invocation {
        Invocation { args: vec![], stdin: wrap_prompt(req, schema) }
    }
    fn parse(&self, out: &RunOutput) -> VkResult<Parsed> {
        fail_if_bad_status(out, "agent")?;
        Ok(Parsed { value: extract_json_object(&out.stdout)?, ..Default::default() })
    }
}

pub fn by_name(name: &str) -> Box<dyn AgentAdapter> {
    let base = std::path::Path::new(name).file_stem().and_then(|s| s.to_str()).unwrap_or(name);
    match base {
        "claude" | "claude-code" => Box::new(ClaudeCode),
        "codex" => Box::new(Codex),
        "gemini" => Box::new(Gemini),
        "qwen" | "qwen-code" => Box::new(QwenCode),
        _ => Box::new(Generic),
    }
}
