//! Fournisseurs HTTP : Anthropic, tout endpoint OpenAI-compatible (OpenAI,
//! Mistral, Groq, OpenRouter, LM Studio, llama.cpp…), Ollama.
//! Ajouter un fournisseur : un `impl Provider` ici + un cas dans [`build`]
//! (voir `docs/extending/add-provider.md`). Un endpoint OpenAI-compatible
//! ne demande **aucun code** : `flavor = "openai"` + `base_url` dans le profil.

use crate::egress::{base_url_of, GuardedHttp};
use crate::pricing::Pricing;
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{Duration, Instant};
use vk_config::ProviderCfg;
use vk_secrets::Secret;
use vk_types::provider::{extract_json_object, run_cancellable, wrap_document_prompt, CancelToken, Caps, Provider};
use vk_types::{now_iso, LlmRequest, LlmTask, ProviderKind, Usage, VkError, VkResult};

pub struct HttpProvider {
    cfg: ProviderCfg,
    flavor: Flavor,
    base: String,
    http: GuardedHttp,
    key: Option<Secret>,
    pricing: Arc<Pricing>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flavor {
    Anthropic,
    OpenAi,
    Ollama,
}

pub fn flavor_of(cfg: &ProviderCfg) -> Flavor {
    match cfg.flavor.as_deref() {
        Some("anthropic") => Flavor::Anthropic,
        Some("ollama") => Flavor::Ollama,
        Some(_) => Flavor::OpenAi,
        None if cfg.kind == ProviderKind::Local && cfg.base_url.as_deref().map(|u| u.contains(":11434")).unwrap_or(false) => Flavor::Ollama,
        None => Flavor::OpenAi,
    }
}

pub fn build(cfg: &ProviderCfg, http: GuardedHttp, key: Option<Secret>, pricing: Arc<Pricing>) -> VkResult<HttpProvider> {
    if cfg.kind == ProviderKind::Agent {
        return Err(VkError::Config(format!("{} : un agent CLI se construit dans vk-agents", cfg.id)));
    }
    if cfg.kind == ProviderKind::Api && key.is_none() {
        return Err(VkError::Config(format!("{} : aucune clé dans le trousseau (vk secrets set {})", cfg.id, cfg.id)));
    }
    Ok(HttpProvider { flavor: flavor_of(cfg), base: base_url_of(cfg)?, cfg: cfg.clone(), http, key, pricing })
}

fn opt_u64(v: &Value, p: &str) -> Option<u64> {
    v.pointer(p).and_then(|x| x.as_u64())
}

/// Vrai uniquement si une erreur HTTP 400 rejette explicitement `response_format` /
/// `json_schema` / les sorties structurées (évite un repli inutile sur une clé invalide
/// ou un modèle inconnu).
fn is_json_schema_rejection(body: &str) -> bool {
    let lower = body.to_ascii_lowercase();
    lower.contains("response_format")
        || lower.contains("json_schema")
        || lower.contains("json schema")
        || lower.contains("structured output")
        || lower.contains("structured_output")
}

/// Message d'erreur de l'API, tronqué et sans écho de la requête.
/// Les erreurs client déterministes (400, 401, 403, 404 : requête invalide, clé refusée,
/// modèle absent) sont renvoyées en `VkError::Config` pour éviter 3 réessais inutiles ;
/// 408, 429 et 5xx restent transitoires (`VkError::Other`).
fn api_error(status: u16, body: &str) -> VkError {
    let msg = serde_json::from_str::<Value>(body)
        .ok()
        .and_then(|v| v.pointer("/error/message").or_else(|| v.get("error")).and_then(|m| m.as_str().map(String::from)))
        .unwrap_or_else(|| body.chars().take(200).collect());
    let text = format!("HTTP {status} : {msg}");
    if matches!(status, 400 | 401 | 403 | 404) {
        VkError::Config(text)
    } else {
        VkError::Other(text)
    }
}

impl HttpProvider {
    fn timeout(&self) -> Duration {
        Duration::from_secs(self.cfg.timeout_s.clamp(5, 900))
    }

    fn do_call(&self, req: &LlmRequest, schema: &Value, cancel: &CancelToken) -> VkResult<(Value, Usage)> {
        let deadline = Instant::now() + self.timeout();
        self.do_call_until(req, schema, cancel, deadline)
    }

    pub(crate) fn do_call_until(
        &self,
        req: &LlmRequest,
        schema: &Value,
        cancel: &CancelToken,
        deadline: Instant,
    ) -> VkResult<(Value, Usage)> {
        if cancel.is_cancelled() {
            return Err(VkError::Cancelled);
        }
        let model = self.model_for(req);
        if model.is_empty() {
            return Err(VkError::Config(format!("{} : aucun modèle configuré (model_fast / model_smart)", self.cfg.id)));
        }
        let started = Instant::now();
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(VkError::Other("délai dépassé".into()));
        }
        let (system, prompt) = wrap_document_prompt(&req.system, &req.prompt);
        let (out, input_opt, output_opt, cached) = match self.flavor {
            Flavor::Anthropic => {
                let body = json!({
                    "model": model,
                    "max_tokens": req.max_output_tokens,
                    "system": system,
                    "messages": [{"role": "user", "content": prompt}],
                    "tools": [{"name": "emit", "description": "Rend le résultat structuré.", "input_schema": schema}],
                    "tool_choice": {"type": "tool", "name": "emit"}
                });
                let key = self.key.as_ref().map(|k| k.expose().to_string()).unwrap_or_default();
                let r = self.http.post_json(
                    &self.cfg.id,
                    &format!("{}/v1/messages", self.base),
                    &[("x-api-key", key), ("anthropic-version", "2023-06-01".into())],
                    &body,
                    remaining,
                )?;
                if r.status != 200 {
                    return Err(api_error(r.status, &r.body));
                }
                let v: Value = serde_json::from_str(&r.body).map_err(|e| VkError::InvalidOutput(e.to_string()))?;
                let input = v
                    .get("content")
                    .and_then(|c| c.as_array())
                    .and_then(|a| a.iter().find(|b| b.get("type").and_then(|t| t.as_str()) == Some("tool_use")))
                    .and_then(|b| b.get("input").cloned())
                    .ok_or_else(|| VkError::InvalidOutput("pas de bloc tool_use".into()))?;
                (
                    input,
                    opt_u64(&v, "/usage/input_tokens"),
                    opt_u64(&v, "/usage/output_tokens"),
                    opt_u64(&v, "/usage/cache_read_input_tokens").unwrap_or(0),
                )
            }
            Flavor::OpenAi => {
                let mut body = json!({
                    "model": model,
                    "max_tokens": req.max_output_tokens,
                    "messages": [{"role": "system", "content": system}, {"role": "user", "content": prompt}],
                    "response_format": {"type": "json_schema", "json_schema": {"name": "output", "strict": true, "schema": schema}},
                    "temperature": 0
                });
                let mut headers = vec![];
                if let Some(k) = &self.key {
                    headers.push(("authorization", format!("Bearer {}", k.expose())));
                }
                let url = format!("{}/chat/completions", self.base);
                let mut r = self.http.post_json(&self.cfg.id, &url, &headers, &body, remaining)?;
                if r.status == 400 {
                    if cancel.is_cancelled() {
                        return Err(VkError::Cancelled);
                    }
                    if is_json_schema_rejection(&r.body) {
                        let remaining = deadline.saturating_duration_since(Instant::now());
                        if remaining.is_zero() {
                            return Err(VkError::Other("délai dépassé avant repli json_object".into()));
                        }
                        // Endpoint sans json_schema : repli sur le mode JSON simple (validation stricte côté app).
                        body["response_format"] = json!({"type": "json_object"});
                        r = self.http.post_json(&self.cfg.id, &url, &headers, &body, remaining)?;
                    }
                }
                if r.status != 200 {
                    return Err(api_error(r.status, &r.body));
                }
                let v: Value = serde_json::from_str(&r.body).map_err(|e| VkError::InvalidOutput(e.to_string()))?;
                let content = v.pointer("/choices/0/message/content").and_then(|c| c.as_str()).unwrap_or("");
                (
                    extract_json_object(content)?,
                    opt_u64(&v, "/usage/prompt_tokens"),
                    opt_u64(&v, "/usage/completion_tokens"),
                    opt_u64(&v, "/usage/prompt_tokens_details/cached_tokens").unwrap_or(0),
                )
            }
            Flavor::Ollama => {
                let mut options = json!({"temperature": 0, "num_predict": req.max_output_tokens});
                // Bridage thermique (Lot E1) : seulement si le moteur en demande un.
                if let Some(n) = req.local.num_thread {
                    options["num_thread"] = json!(n);
                }
                if let Some(n) = req.local.num_ctx {
                    options["num_ctx"] = json!(n);
                }
                let body = json!({
                    "model": model,
                    "stream": false,
                    "format": schema,
                    "options": options,
                    "messages": [{"role": "system", "content": system}, {"role": "user", "content": prompt}]
                });
                let r = self.http.post_json(&self.cfg.id, &format!("{}/api/chat", self.base), &[], &body, remaining)?;
                if r.status != 200 {
                    return Err(api_error(r.status, &r.body));
                }
                let v: Value = serde_json::from_str(&r.body).map_err(|e| VkError::InvalidOutput(e.to_string()))?;
                let content = v.pointer("/message/content").and_then(|c| c.as_str()).unwrap_or("");
                (extract_json_object(content)?, opt_u64(&v, "/prompt_eval_count"), opt_u64(&v, "/eval_count"), 0)
            }
        };
        let measured = input_opt.is_some() && output_opt.is_some();
        let input = input_opt.unwrap_or_else(|| vk_types::estimate_tokens(&req.system) + vk_types::estimate_tokens(&req.prompt));
        let output = output_opt.unwrap_or_else(|| vk_types::estimate_tokens(&out.to_string()));
        let usage = Usage {
            provider: self.cfg.id.clone(),
            model: model.clone(),
            input_tokens: input,
            output_tokens: output,
            cached_tokens: cached,
            cost_estimate: self.pricing.cost(&model, input, output, cached),
            measured,
            job_id: req.job_id.clone(),
            at: now_iso(),
            latency_ms: started.elapsed().as_millis() as u64,
        };
        Ok((out, usage))
    }
}

impl Provider for HttpProvider {
    fn id(&self) -> &str {
        &self.cfg.id
    }
    fn kind(&self) -> ProviderKind {
        self.cfg.kind
    }
    fn caps(&self) -> Caps {
        Caps { json_schema: true, max_context: 128_000, local: self.cfg.kind == ProviderKind::Local, measured_usage: true }
    }
    fn model_for(&self, req: &LlmRequest) -> String {
        if let Some(m) = req.model.as_ref().filter(|m| !m.is_empty()) {
            return m.clone();
        }
        let fast = self.cfg.model_fast.clone();
        let smart = self.cfg.model_smart.clone();
        match req.task {
            LlmTask::Classify => fast.or(smart),
            _ => smart.or(fast),
        }
        .unwrap_or_default()
    }
    fn call_json(&self, req: &LlmRequest, schema: &Value, cancel: &CancelToken) -> VkResult<(Value, Usage)> {
        if !self.cfg.kind.allows(req.sensitivity) {
            return Err(VkError::Sensitivity(format!("{} ne peut pas recevoir un contenu {:?}", self.cfg.id, req.sensitivity)));
        }
        let me = HttpProvider {
            cfg: self.cfg.clone(),
            flavor: self.flavor,
            base: self.base.clone(),
            http: self.http.clone(),
            key: self.key.clone(),
            pricing: self.pricing.clone(),
        };
        let (req, schema, cancel_bg) = (req.clone(), schema.clone(), cancel.clone());
        run_cancellable(cancel, move || me.do_call(&req, &schema, &cancel_bg))
    }
}
