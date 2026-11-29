//! Garde-fou réseau (P1) à l'exécution. **Toute** requête HTTP de l'app passe
//! par [`GuardedHttp`] :
//! * liste blanche d'hôtes dérivée des fournisseurs déclarés dans le profil ;
//! * HTTPS obligatoire, sauf boucle locale (127.0.0.1 / ::1 / localhost) ;
//! * redirections refusées (aucune) ;
//! * résolution DNS filtrée : un hôte distant ne peut pas résoudre vers une
//!   adresse privée/locale (anti DNS-rebinding) et un fournisseur local ne
//!   peut résoudre que vers la boucle locale ;
//! * pas de proxy implicite (variables d'environnement ignorées) ;
//! * chaque tentative (autorisée ou refusée) est remise à un [`EgressSink`]
//!   pour l'écran Audit — hash du payload uniquement, jamais le contenu.

#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use sha2::{Digest, Sha256};
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::sync::Arc;
use std::time::Duration;
use url::Url;
use vk_config::{Profile, ProviderCfg};
use vk_types::{now_iso, EgressRecord, ProviderKind, VkError, VkResult};

pub trait EgressSink: Send + Sync {
    fn record(&self, r: EgressRecord);
}

/// Puits qui ne garde rien (tests).
pub struct NullSink;
impl EgressSink for NullSink {
    fn record(&self, _r: EgressRecord) {}
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllowedHost {
    pub provider: String,
    pub scheme: String,
    pub host: String,
    pub port: u16,
    pub loopback: bool,
}

/// Hôte par défaut d'une API connue (si `base_url` n'est pas donnée).
pub fn default_base_url(flavor: &str) -> Option<&'static str> {
    Some(match flavor {
        "anthropic" => "https://api.anthropic.com",
        "openai" => "https://api.openai.com/v1",
        "mistral" => "https://api.mistral.ai/v1",
        "groq" => "https://api.groq.com/openai/v1",
        "openrouter" => "https://openrouter.ai/api/v1",
        "ollama" => "http://127.0.0.1:11434",
        _ => return None,
    })
}

pub fn base_url_of(p: &ProviderCfg) -> VkResult<String> {
    if let Some(u) = &p.base_url {
        return Ok(u.trim_end_matches('/').to_string());
    }
    let flavor = p.flavor.as_deref().unwrap_or("");
    default_base_url(flavor)
        .map(String::from)
        .ok_or_else(|| VkError::Config(format!("{} : base_url manquante (flavor « {flavor} » inconnu)", p.id)))
}

fn is_loopback_host(h: &str) -> bool {
    let h = h.trim_start_matches('[').trim_end_matches(']');
    h == "localhost" || h.parse::<IpAddr>().map(|ip| ip.is_loopback()).unwrap_or(false)
}

fn is_private(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => {
            v.is_private()
                || v.is_loopback()
                || v.is_link_local()
                || v.is_unspecified()
                || v.is_broadcast()
                || v.octets()[0] == 100 && (v.octets()[1] & 0xC0) == 64
        }
        IpAddr::V6(v) => {
            v.is_loopback() || v.is_unspecified() || (v.segments()[0] & 0xfe00) == 0xfc00 || (v.segments()[0] & 0xffc0) == 0xfe80
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct EgressGuard {
    allowed: Vec<AllowedHost>,
}

impl EgressGuard {
    /// Liste blanche construite **uniquement** à partir des fournisseurs
    /// `api` et `local` du profil (les agents CLI gèrent leur propre réseau).
    pub fn from_profile(p: &Profile) -> VkResult<Self> {
        let mut allowed = vec![];
        for pc in &p.providers {
            if pc.kind == ProviderKind::Agent {
                continue;
            }
            let base = base_url_of(pc)?;
            let u = Url::parse(&base).map_err(|e| VkError::Config(format!("{} : URL invalide ({e})", pc.id)))?;
            let host = u.host_str().unwrap_or("").to_string();
            let loopback = is_loopback_host(&host);
            if pc.kind == ProviderKind::Local && !loopback {
                return Err(VkError::Config(format!("{} : fournisseur local hors boucle locale", pc.id)));
            }
            if !loopback && u.scheme() != "https" {
                return Err(VkError::Config(format!("{} : HTTPS obligatoire pour un hôte distant", pc.id)));
            }
            allowed.push(AllowedHost {
                provider: pc.id.clone(),
                scheme: u.scheme().into(),
                host,
                port: u.port_or_known_default().unwrap_or(443),
                loopback,
            });
        }
        Ok(Self { allowed })
    }

    pub fn hosts(&self) -> &[AllowedHost] {
        &self.allowed
    }

    /// Vérifie qu'une URL est autorisée **pour ce fournisseur**.
    pub fn check(&self, provider: &str, url: &str) -> VkResult<AllowedHost> {
        let u = Url::parse(url).map_err(|e| VkError::Egress(format!("URL invalide : {e}")))?;
        if !u.username().is_empty() || u.password().is_some() {
            return Err(VkError::Egress("identifiants dans l'URL refusés".into()));
        }
        let host = u.host_str().unwrap_or("").to_string();
        let port = u.port_or_known_default().unwrap_or(0);
        let a = self
            .allowed
            .iter()
            .find(|a| a.provider == provider && a.host.eq_ignore_ascii_case(&host) && a.port == port && a.scheme == u.scheme())
            .ok_or_else(|| VkError::Egress(format!("{host}:{port} non déclaré pour {provider}")))?;
        if !a.loopback && u.scheme() != "https" {
            return Err(VkError::Egress("HTTPS obligatoire".into()));
        }
        Ok(a.clone())
    }
}

/// Résolveur DNS filtré (anti-rebinding).
struct GuardedResolver {
    loopback_only: bool,
}

impl ureq::Resolver for GuardedResolver {
    fn resolve(&self, netloc: &str) -> std::io::Result<Vec<SocketAddr>> {
        let addrs: Vec<SocketAddr> = netloc.to_socket_addrs()?.collect();
        let ok: Vec<SocketAddr> =
            addrs.into_iter().filter(|a| if self.loopback_only { a.ip().is_loopback() } else { !is_private(&a.ip()) }).collect();
        if ok.is_empty() {
            return Err(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "résolution DNS vers une adresse interdite"));
        }
        Ok(ok)
    }
}

/// Client HTTP gardé. Le seul objet de l'app capable d'ouvrir une socket.
#[derive(Clone)]
pub struct GuardedHttp {
    guard: Arc<EgressGuard>,
    sink: Arc<dyn EgressSink>,
    /// Cache d'agents `ureq` (clé = `(loopback_only, timeout_secs)`) pour réutiliser les sessions TLS / keep-alive.
    agents: Arc<std::sync::Mutex<std::collections::BTreeMap<(bool, u64), ureq::Agent>>>,
}

pub struct HttpResponse {
    pub status: u16,
    pub body: String,
}

impl GuardedHttp {
    pub fn new(guard: EgressGuard, sink: Arc<dyn EgressSink>) -> Self {
        Self { guard: Arc::new(guard), sink, agents: Arc::new(std::sync::Mutex::new(std::collections::BTreeMap::new())) }
    }

    pub fn guard(&self) -> &EgressGuard {
        &self.guard
    }

    fn agent(&self, a: &AllowedHost, timeout: Duration) -> ureq::Agent {
        let key = (a.loopback, timeout.as_secs());
        let mut cache = self.agents.lock().unwrap_or_else(|p| p.into_inner());
        cache
            .entry(key)
            .or_insert_with(|| {
                ureq::AgentBuilder::new()
                    .redirects(0)
                    .timeout_connect(Duration::from_secs(10))
                    .timeout(timeout)
                    .user_agent("vault-keeper")
                    .resolver(GuardedResolver { loopback_only: a.loopback })
                    .build()
            })
            .clone()
    }

    /// POST JSON. `headers` peut contenir la clé API (jamais journalisée).
    pub fn post_json(
        &self,
        provider: &str,
        url: &str,
        headers: &[(&str, String)],
        body: &serde_json::Value,
        timeout: Duration,
    ) -> VkResult<HttpResponse> {
        let payload = serde_json::to_string(body).map_err(|e| VkError::Other(e.to_string()))?;
        let sha = hex::encode(Sha256::digest(payload.as_bytes()));
        let host_for_audit = Url::parse(url).ok().and_then(|u| u.host_str().map(String::from)).unwrap_or_default();
        let a = match self.guard.check(provider, url) {
            Ok(a) => a,
            Err(e) => {
                self.sink.record(EgressRecord {
                    at: now_iso(),
                    provider: provider.into(),
                    host: host_for_audit,
                    bytes_out: 0,
                    bytes_in: 0,
                    tokens: 0,
                    payload_sha256: sha,
                    allowed: false,
                    reason: e.to_string(),
                });
                return Err(e);
            }
        };
        let mut req = self.agent(&a, timeout).post(url).set("content-type", "application/json");
        for (k, v) in headers {
            req = req.set(k, v);
        }
        let res = req.send_string(&payload);
        let (status, text, reason) = match res {
            Ok(r) => {
                let st = r.status();
                (st, r.into_string().unwrap_or_default(), "ok".to_string())
            }
            Err(ureq::Error::Status(st, r)) => {
                let t = r.into_string().unwrap_or_default();
                if (300..400).contains(&st) {
                    (st, String::new(), "redirection refusée".to_string())
                } else {
                    (st, t, format!("HTTP {st}"))
                }
            }
            Err(ureq::Error::Transport(t)) => {
                let msg = format!("transport : {t}");
                self.sink.record(EgressRecord {
                    at: now_iso(),
                    provider: provider.into(),
                    host: a.host.clone(),
                    bytes_out: payload.len() as u64,
                    bytes_in: 0,
                    tokens: 0,
                    payload_sha256: sha,
                    allowed: true,
                    reason: msg.clone(),
                });
                return Err(if t.kind() == ureq::ErrorKind::ConnectionFailed {
                    VkError::ProviderUnreachable { provider: provider.into(), detail: msg }
                } else {
                    VkError::Other(msg)
                });
            }
        };
        self.sink.record(EgressRecord {
            at: now_iso(),
            provider: provider.into(),
            host: a.host.clone(),
            bytes_out: payload.len() as u64,
            bytes_in: text.len() as u64,
            tokens: 0,
            payload_sha256: sha,
            allowed: true,
            reason: reason.clone(),
        });
        if (300..400).contains(&status) {
            return Err(VkError::Egress(format!("redirection refusée (HTTP {status})")));
        }
        Ok(HttpResponse { status, body: text })
    }

    /// Capture Web opt-in strictement auditée : HTTPS uniquement, aucun identifiant dans l'URL,
    /// résolution DNS filtrée contre le SSRF / DNS-rebinding (refuse privé/loopback/link-local),
    /// taille bornée à 2 Mio, aucune redirection. Journalisé dans l'audit sous `web-clipper`.
    pub fn fetch_public_url(sink: Arc<dyn EgressSink>, url: &str) -> VkResult<String> {
        let u = Url::parse(url.trim()).map_err(|e| VkError::Egress(format!("URL invalide : {e}")))?;
        if u.scheme() != "https" {
            return Err(VkError::Egress("capture web : HTTPS obligatoire".into()));
        }
        if !u.username().is_empty() || u.password().is_some() {
            return Err(VkError::Egress("capture web : identifiants dans l'URL refusés".into()));
        }
        let host = u.host_str().filter(|h| !h.is_empty()).ok_or_else(|| VkError::Egress("hôte manquant".into()))?.to_string();
        if is_loopback_host(&host) {
            return Err(VkError::Egress("capture web : hôte local interdit".into()));
        }
        let port = u.port_or_known_default().unwrap_or(443);
        let allowed_host =
            AllowedHost { provider: "web-clipper".into(), scheme: "https".into(), host: host.clone(), port, loopback: false };
        let sha = hex::encode(Sha256::digest(url.as_bytes()));
        let guard = EgressGuard { allowed: vec![allowed_host.clone()] };
        let http = GuardedHttp::new(guard, sink.clone());
        let agent = http.agent(&allowed_host, Duration::from_secs(20));
        let res = agent.get(u.as_str()).set("user-agent", "VaultKeeper/0.1 (local-note-clipper)").call();
        let (status, body, reason) = match res {
            Ok(r) => {
                use std::io::Read;
                let st = r.status();
                let mut buf = Vec::new();
                r.into_reader().take(2 * 1024 * 1024).read_to_end(&mut buf).map_err(|e| VkError::Other(format!("lecture web : {e}")))?;
                (st, String::from_utf8_lossy(&buf).into_owned(), "ok".to_string())
            }
            Err(ureq::Error::Status(st, _)) => (st, String::new(), format!("HTTP {st}")),
            Err(ureq::Error::Transport(t)) => {
                let msg = format!("transport : {t}");
                sink.record(EgressRecord {
                    at: now_iso(),
                    provider: "web-clipper".into(),
                    host,
                    bytes_out: 0,
                    bytes_in: 0,
                    tokens: 0,
                    payload_sha256: sha,
                    allowed: false,
                    reason: msg.clone(),
                });
                return Err(VkError::Other(msg));
            }
        };
        sink.record(EgressRecord {
            at: now_iso(),
            provider: "web-clipper".into(),
            host,
            bytes_out: 0,
            bytes_in: body.len() as u64,
            tokens: 0,
            payload_sha256: sha,
            allowed: (200..300).contains(&status),
            reason: reason.clone(),
        });
        if !(200..300).contains(&status) {
            return Err(VkError::Egress(format!("capture web refusée ({reason})")));
        }
        Ok(body)
    }

    /// Embeddings 100 % locaux via Ollama (`/api/embeddings`, boucle locale uniquement).
    pub fn embed_local_ollama(&self, provider: &str, base_url: &str, model: &str, text: &str) -> VkResult<Vec<f32>> {
        let u = Url::parse(base_url).map_err(|e| VkError::Config(format!("URL Ollama invalide : {e}")))?;
        let host = u.host_str().unwrap_or("");
        if !is_loopback_host(host) {
            return Err(VkError::Egress("embeddings : boucle locale uniquement".into()));
        }
        let endpoint = format!("{}/api/embeddings", base_url.trim_end_matches('/'));
        let prompt: String = text.chars().take(4_000).collect();
        let body = serde_json::json!({ "model": model, "prompt": prompt });
        let resp = self.post_json(provider, &endpoint, &[], &body, Duration::from_secs(20))?;
        if resp.status != 200 {
            return Err(VkError::Other(format!("Ollama embeddings HTTP {}", resp.status)));
        }
        let v: serde_json::Value = serde_json::from_str(&resp.body).map_err(|e| VkError::Other(format!("JSON embeddings : {e}")))?;
        let arr = v.get("embedding").and_then(|x| x.as_array()).ok_or_else(|| VkError::Other("champ embedding manquant".into()))?;
        let vec: Vec<f32> = arr.iter().filter_map(|x| x.as_f64().map(|f| f as f32)).collect();
        if vec.is_empty() {
            return Err(VkError::Other("vecteur d'embedding vide".into()));
        }
        Ok(vec)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile() -> Profile {
        Profile::parse(
            r#"
version = 1
[[providers]]
id = "anthropic"
kind = "api"
flavor = "anthropic"
[[providers]]
id = "ollama"
kind = "local"
base_url = "http://127.0.0.1:11434"
[[providers]]
id = "claude"
kind = "agent"
command = "claude"
"#,
        )
        .unwrap()
    }

    #[test]
    fn allowlist_from_profile() {
        let g = EgressGuard::from_profile(&profile()).unwrap();
        assert_eq!(g.hosts().len(), 2, "les agents CLI ne sont pas dans la liste");
        g.check("anthropic", "https://api.anthropic.com/v1/messages").unwrap();
        g.check("ollama", "http://127.0.0.1:11434/api/chat").unwrap();
    }

    #[test]
    fn denies_everything_else() {
        let g = EgressGuard::from_profile(&profile()).unwrap();
        for (p, u) in [
            ("anthropic", "http://api.anthropic.com/v1/messages"),          // pas HTTPS
            ("anthropic", "https://api.anthropic.com.evil.com/x"),          // suffixe
            ("anthropic", "https://evil.com/?h=api.anthropic.com"),         // autre hôte
            ("anthropic", "https://api.anthropic.com:8443/x"),              // autre port
            ("ollama", "https://api.anthropic.com/v1/messages"),            // hôte d'un autre fournisseur
            ("ollama", "http://127.0.0.1:9999/x"),                          // autre port local
            ("inconnu", "https://api.anthropic.com/v1/messages"),           // fournisseur non déclaré
            ("anthropic", "https://user:pw@api.anthropic.com/v1/messages"), // identifiants dans l'URL
            ("anthropic", "file:///etc/passwd"),
        ] {
            assert!(g.check(p, u).is_err(), "{p} {u} aurait dû être refusé");
        }
    }

    #[test]
    fn private_ranges() {
        for ip in
            ["10.0.0.1", "192.168.1.1", "172.16.0.1", "127.0.0.1", "169.254.169.254", "100.64.0.1", "::1", "fd00::1", "fe80::1", "0.0.0.0"]
        {
            assert!(is_private(&ip.parse().unwrap()), "{ip}");
        }
        assert!(!is_private(&"1.1.1.1".parse().unwrap()));
    }

    #[test]
    fn empty_profile_allows_nothing() {
        let g = EgressGuard::from_profile(&Profile::default()).unwrap();
        assert!(g.hosts().is_empty());
        assert!(g.check("x", "https://example.com").is_err());
    }
}
