//! Tests de sélection + tests réseau contre un faux serveur HTTP local
//! (preuve que seuls les hôtes déclarés sont contactés).
#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use super::*;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use vk_types::provider::{CancelToken, Provider};
use vk_types::{EgressRecord, LlmRequest};

fn profile(extra: &str) -> Profile {
    Profile::parse(&format!(
        r#"
version = 1
[[providers]]
id = "local"
kind = "local"
flavor = "ollama"
base_url = "http://127.0.0.1:11434"
model_fast = "m"
[[providers]]
id = "cloud"
kind = "api"
flavor = "anthropic"
model_fast = "c"
[[providers]]
id = "agent"
kind = "agent"
command = "claude"
{extra}
"#
    ))
    .unwrap()
}

fn none() -> BTreeSet<String> {
    BTreeSet::new()
}

#[test]
fn select_respects_routing_policy_and_sensitivity() {
    let mut p = profile("");
    p.llm.routing.insert("distill".into(), "cloud".into());
    assert_eq!(select(&p, LlmTask::Distill, Sensitivity::Private, &none()).unwrap(), "cloud");
    // secret ⇒ local, même si le routage dit cloud
    assert_eq!(select(&p, LlmTask::Distill, Sensitivity::Secret, &none()).unwrap(), "local");
    // cloud en pause ⇒ repli local
    let paused: BTreeSet<String> = ["cloud".to_string()].into();
    assert_eq!(select(&p, LlmTask::Distill, Sensitivity::Private, &paused).unwrap(), "local");
    // sans repli ⇒ Paused
    p.llm.local_fallback = false;
    assert!(matches!(select(&p, LlmTask::Distill, Sensitivity::Private, &paused), Err(VkError::Paused(_))));
}

#[test]
fn a_secret_job_waits_for_its_paused_local_provider() {
    let mut p = profile("");
    let paused = ["local".to_string()].into();
    assert!(matches!(select(&p, LlmTask::Distill, Sensitivity::Secret, &paused), Err(VkError::Paused(_))));
    p.providers.iter_mut().find(|x| x.id == "local").unwrap().enabled = false;
    assert!(matches!(select(&p, LlmTask::Distill, Sensitivity::Secret, &paused), Err(VkError::Sensitivity(_))));
}

#[test]
fn disabled_provider_is_skipped_by_policy() {
    let mut p = profile("");
    p.providers.iter_mut().find(|x| x.id == "local").unwrap().enabled = false;
    // local_first mais local désactivé ⇒ cloud (api) par l'ordre de la politique
    assert_eq!(select(&p, LlmTask::Distill, Sensitivity::Private, &none()).unwrap(), "cloud");
    // secret ⇒ plus aucun local disponible
    assert!(matches!(select(&p, LlmTask::Distill, Sensitivity::Secret, &none()), Err(VkError::Sensitivity(_))));
}

#[test]
fn routed_but_disabled_behaves_like_paused() {
    let mut p = profile("");
    p.llm.routing.insert("distill".into(), "cloud".into());
    p.providers.iter_mut().find(|x| x.id == "cloud").unwrap().enabled = false;
    // repli local
    assert_eq!(select(&p, LlmTask::Distill, Sensitivity::Private, &none()).unwrap(), "local");
    // sans repli ⇒ erreur de config claire, pas de bascule cloud
    p.llm.local_fallback = false;
    match select(&p, LlmTask::Distill, Sensitivity::Private, &none()) {
        Err(VkError::Config(m)) => assert!(m.contains("désactivé"), "{m}"),
        other => panic!("attendu Config, obtenu {other:?}"),
    }
}

#[test]
fn priority_then_declaration_order_within_kind() {
    let mut p = profile("");
    let mut second = p.providers[0].clone();
    second.id = "local2".into();
    p.providers.insert(1, second.clone());
    // à priorité égale : ordre de déclaration
    assert_eq!(select(&p, LlmTask::Distill, Sensitivity::Private, &none()).unwrap(), "local");
    // priorité plus petite = d'abord
    p.providers.iter_mut().find(|x| x.id == "local2").unwrap().priority = 10;
    assert_eq!(select(&p, LlmTask::Distill, Sensitivity::Private, &none()).unwrap(), "local2");
    // local2 désactivé ⇒ retour à local
    p.providers.iter_mut().find(|x| x.id == "local2").unwrap().enabled = false;
    assert_eq!(select(&p, LlmTask::Distill, Sensitivity::Private, &none()).unwrap(), "local");
}

#[test]
fn local_only_never_goes_to_cloud() {
    let mut p = profile("");
    p.llm.policy = vk_config::LlmPolicy::LocalOnly;
    p.llm.routing.insert("distill".into(), "cloud".into());
    assert_eq!(select(&p, LlmTask::Distill, Sensitivity::Public, &none()).unwrap(), "local");
    let paused: BTreeSet<String> = ["local".to_string()].into();
    assert!(select(&p, LlmTask::Distill, Sensitivity::Public, &paused).is_err());
}

#[test]
fn secret_without_local_is_refused() {
    let mut p = profile("");
    p.providers.retain(|x| x.id != "local");
    assert!(matches!(select(&p, LlmTask::Distill, Sensitivity::Secret, &none()), Err(VkError::Sensitivity(_))));
}

#[test]
fn policy_off() {
    let mut p = profile("");
    p.llm.policy = vk_config::LlmPolicy::Off;
    assert!(select(&p, LlmTask::Classify, Sensitivity::Public, &none()).is_err());
}

// ------------------------------------------------------------------ faux serveur

struct Spy {
    port: u16,
    hits: Arc<AtomicUsize>,
    bodies: Arc<Mutex<Vec<String>>>,
}

/// Serveur HTTP minimal : répond `response` (statut, corps) à chaque requête.
fn spy(status: u16, extra_headers: &'static str, body: &'static str) -> Spy {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    let hits = Arc::new(AtomicUsize::new(0));
    let bodies = Arc::new(Mutex::new(vec![]));
    let (h, b) = (hits.clone(), bodies.clone());
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            h.fetch_add(1, Ordering::SeqCst);
            let mut r = BufReader::new(s.try_clone().unwrap());
            let mut len = 0usize;
            loop {
                let mut line = String::new();
                if r.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
                if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap_or(0);
                }
            }
            let mut buf = vec![0u8; len];
            let _ = r.read_exact(&mut buf);
            b.lock().unwrap().push(String::from_utf8_lossy(&buf).into_owned());
            let _ = write!(s, "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\n{extra_headers}connection: close\r\n\r\n{body}", body.len());
        }
    });
    Spy { port, hits, bodies }
}

#[derive(Default)]
struct VecSink(Mutex<Vec<EgressRecord>>);
impl EgressSink for VecSink {
    fn record(&self, r: EgressRecord) {
        self.0.lock().unwrap().push(r);
    }
}

fn local_provider(port: u16, flavor: &str) -> (Profile, vk_config::ProviderCfg) {
    let p = Profile::parse(&format!(
        r#"
version = 1
[[providers]]
id = "loc"
kind = "local"
flavor = "{flavor}"
base_url = "http://127.0.0.1:{port}"
model_fast = "test-model"
timeout_s = 5
"#
    ))
    .unwrap();
    let c = p.providers[0].clone();
    (p, c)
}

fn req() -> LlmRequest {
    LlmRequest {
        task: LlmTask::Classify,
        system: "sys".into(),
        prompt: "contenu masqué".into(),
        max_output_tokens: 100,
        sensitivity: Sensitivity::Secret,
        job_id: Some("j1".into()),
        model: None,
        local: Default::default(),
    }
}

#[test]
fn ollama_call_measures_tokens_and_audits() {
    let s = spy(200, "", r#"{"message":{"content":"{\"title\":\"ok\"}"},"prompt_eval_count":12,"eval_count":3}"#);
    let (p, cfg) = local_provider(s.port, "ollama");
    let sink = Arc::new(VecSink::default());
    let http = GuardedHttp::new(EgressGuard::from_profile(&p).unwrap(), sink.clone());
    let prov = providers::build(&cfg, http, None, Arc::new(Pricing::default())).unwrap();
    let (v, u) = prov.call_json(&req(), &serde_json::json!({"type":"object"}), &CancelToken::new()).unwrap();
    assert_eq!(v["title"], "ok");
    assert_eq!((u.input_tokens, u.output_tokens, u.measured), (12, 3, true));
    let rec = sink.0.lock().unwrap();
    assert_eq!(rec.len(), 1);
    assert!(rec[0].allowed && rec[0].host == "127.0.0.1");
    // l'audit contient un hash, jamais le contenu
    assert_eq!(rec[0].payload_sha256.len(), 64);
    assert!(!format!("{rec:?}").contains("contenu masqué"));
    assert!(s.bodies.lock().unwrap()[0].contains("contenu masqué"));
}

#[test]
fn openai_compatible_local_server() {
    let s = spy(
        200,
        "",
        r#"{"choices":[{"message":{"content":"```json\n{\"a\":1}\n```"}}],"usage":{"prompt_tokens":5,"completion_tokens":2}}"#,
    );
    let (p, cfg) = local_provider(s.port, "openai");
    let http = GuardedHttp::new(EgressGuard::from_profile(&p).unwrap(), Arc::new(NullSink));
    let prov = providers::build(&cfg, http, None, Arc::new(Pricing::default())).unwrap();
    let (v, u) = prov.call_json(&req(), &serde_json::json!({"type":"object"}), &CancelToken::new()).unwrap();
    assert_eq!(v["a"], 1);
    assert_eq!(u.total_tokens(), 7);
}

#[test]
fn redirect_is_refused_and_not_followed() {
    let target = spy(200, "", "{}");
    let loc: &'static str = Box::leak(format!("location: http://127.0.0.1:{}/\r\n", target.port).into_boxed_str());
    let s = spy(302, loc, "");
    let (p, cfg) = local_provider(s.port, "ollama");
    let http = GuardedHttp::new(EgressGuard::from_profile(&p).unwrap(), Arc::new(NullSink));
    let prov = providers::build(&cfg, http, None, Arc::new(Pricing::default())).unwrap();
    let r = prov.call_json(&req(), &serde_json::json!({}), &CancelToken::new());
    assert!(r.is_err());
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(target.hits.load(Ordering::SeqCst), 0, "la redirection ne doit pas être suivie");
}

#[test]
fn undeclared_host_never_contacted() {
    let declared = spy(200, "", "{}");
    let other = spy(200, "", "{}");
    let (p, _) = local_provider(declared.port, "ollama");
    let sink = Arc::new(VecSink::default());
    let http = GuardedHttp::new(EgressGuard::from_profile(&p).unwrap(), sink.clone());
    let r =
        http.post_json("loc", &format!("http://127.0.0.1:{}/api/chat", other.port), &[], &serde_json::json!({}), Duration::from_secs(2));
    assert!(matches!(r, Err(VkError::Egress(_))));
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(other.hits.load(Ordering::SeqCst), 0);
    let rec = sink.0.lock().unwrap();
    assert!(!rec[0].allowed, "la tentative refusée est journalisée");
}

#[test]
fn api_provider_requires_key_and_refuses_secret_content() {
    let p = profile("");
    let cfg = p.provider("cloud").unwrap();
    let http = GuardedHttp::new(EgressGuard::from_profile(&p).unwrap(), Arc::new(NullSink));
    assert!(providers::build(cfg, http.clone(), None, Arc::new(Pricing::default())).is_err());
    let prov = providers::build(cfg, http, Some(vk_secrets::Secret::new("k")), Arc::new(Pricing::default())).unwrap();
    // contenu secret vers une API cloud : refusé AVANT tout réseau
    assert!(matches!(prov.call_json(&req(), &serde_json::json!({}), &CancelToken::new()), Err(VkError::Sensitivity(_))));
}

#[test]
fn cancelled_call_returns_immediately() {
    // serveur qui ne répond jamais
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let _keep: Vec<_> = l.incoming().take(1).collect();
        std::thread::sleep(Duration::from_secs(30));
    });
    let (p, cfg) = local_provider(port, "ollama");
    let http = GuardedHttp::new(EgressGuard::from_profile(&p).unwrap(), Arc::new(NullSink));
    let prov = providers::build(&cfg, http, None, Arc::new(Pricing::default())).unwrap();
    let c = CancelToken::new();
    let c2 = c.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        c2.cancel();
    });
    let t = std::time::Instant::now();
    assert!(matches!(prov.call_json(&req(), &serde_json::json!({}), &c), Err(VkError::Cancelled)));
    assert!(t.elapsed() < Duration::from_secs(1), "pause < 1 s");
}

#[test]
fn request_model_overrides_provider_model() {
    let s = spy(200, "", r#"{"message":{"content":"{\"a\":1}"},"prompt_eval_count":1,"eval_count":1}"#);
    let (p, cfg) = local_provider(s.port, "ollama");
    let http = GuardedHttp::new(EgressGuard::from_profile(&p).unwrap(), Arc::new(NullSink));
    let prov = providers::build(&cfg, http, None, Arc::new(Pricing::default())).unwrap();
    let mut r = req();
    r.model = Some("modele-impose".into());
    prov.call_json(&r, &serde_json::json!({"type":"object"}), &CancelToken::new()).unwrap();
    assert!(s.bodies.lock().unwrap()[0].contains("modele-impose"));
    assert_eq!(prov.model_for(&r), "modele-impose");
}

#[test]
fn ollama_options_carry_thermal_hints_only_when_set() {
    let s = spy(200, "", r#"{"message":{"content":"{\"a\":1}"},"prompt_eval_count":1,"eval_count":1}"#);
    let (p, cfg) = local_provider(s.port, "ollama");
    let http = GuardedHttp::new(EgressGuard::from_profile(&p).unwrap(), Arc::new(NullSink));
    let prov = providers::build(&cfg, http, None, Arc::new(Pricing::default())).unwrap();
    let schema = serde_json::json!({"type":"object"});
    // Sans bridage : ni num_thread ni num_ctx.
    prov.call_json(&req(), &schema, &CancelToken::new()).unwrap();
    let mut r = req();
    r.local = vk_types::system::LocalHints { num_thread: Some(3), num_ctx: Some(2048) };
    prov.call_json(&r, &schema, &CancelToken::new()).unwrap();
    let bodies = s.bodies.lock().unwrap();
    let v0: serde_json::Value = serde_json::from_str(&bodies[0]).unwrap();
    assert!(v0["options"].get("num_thread").is_none() && v0["options"].get("num_ctx").is_none());
    let v1: serde_json::Value = serde_json::from_str(&bodies[1]).unwrap();
    assert_eq!(v1["options"]["num_thread"], 3);
    assert_eq!(v1["options"]["num_ctx"], 2048);
}

#[test]
fn http_4xx_config_vs_transient_errors() {
    for status in [400, 401, 403, 404] {
        let s = spy(status, "", r#"{"error":"modèle introuvable"}"#);
        let (p, cfg) = local_provider(s.port, "ollama");
        let http = GuardedHttp::new(EgressGuard::from_profile(&p).unwrap(), Arc::new(NullSink));
        let prov = providers::build(&cfg, http, None, Arc::new(Pricing::default())).unwrap();
        let err = prov.call_json(&req(), &serde_json::json!({"type":"object"}), &CancelToken::new()).unwrap_err();
        assert!(matches!(err, VkError::Config(ref m) if m.contains(&format!("HTTP {status}"))), "{status}: {err:?}");
    }
    for status in [408, 429, 500, 503] {
        let s = spy(status, "", r#"{"error":"temporaire"}"#);
        let (p, cfg) = local_provider(s.port, "ollama");
        let http = GuardedHttp::new(EgressGuard::from_profile(&p).unwrap(), Arc::new(NullSink));
        let prov = providers::build(&cfg, http, None, Arc::new(Pricing::default())).unwrap();
        let err = prov.call_json(&req(), &serde_json::json!({"type":"object"}), &CancelToken::new()).unwrap_err();
        assert!(matches!(err, VkError::Other(ref m) if m.contains(&format!("HTTP {status}"))), "{status}: {err:?}");
    }
}
