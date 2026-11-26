//! Détection d'Ollama (lot D5) **sans aucun réseau non-loopback**.
//!
//! `GET {base}/api/tags` n'est tenté que si le schéma est `http` et l'hôte est
//! `127.0.0.1`, `localhost` ou `[::1]` ; sinon on renvoie `reachable = false`
//! sans jamais se connecter. Aucune redirection, délai court.

#![allow(clippy::disallowed_methods, clippy::disallowed_types)]

use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::time::Duration;
use url::Url;
pub use vk_types::OllamaProbe;

/// Résolveur qui n'accepte que la boucle locale (même un nom « localhost » détourné est refusé).
struct LoopbackResolver;
impl ureq::Resolver for LoopbackResolver {
    fn resolve(&self, netloc: &str) -> std::io::Result<Vec<SocketAddr>> {
        let addrs: Vec<SocketAddr> = netloc.to_socket_addrs()?.filter(|a| a.ip().is_loopback()).collect();
        if addrs.is_empty() {
            return Err(std::io::Error::other("hôte non loopback refusé"));
        }
        Ok(addrs)
    }
}

fn is_loopback_host(host: &str) -> bool {
    let h = host.trim_start_matches('[').trim_end_matches(']');
    h.eq_ignore_ascii_case("localhost") || h.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

fn fail(base_url: &str, error: impl Into<String>) -> OllamaProbe {
    OllamaProbe { base_url: base_url.into(), reachable: false, models: vec![], error: Some(error.into()) }
}

/// Sonde Ollama. Ne se connecte jamais à un hôte non loopback.
pub fn probe_ollama(base_url: &str, timeout: Duration) -> OllamaProbe {
    let Ok(u) = Url::parse(base_url) else { return fail(base_url, "URL invalide") };
    if u.scheme() != "http" {
        return fail(base_url, "sondage refusé : seul http://, sur la boucle locale, est autorisé");
    }
    if !u.username().is_empty() || u.password().is_some() {
        return fail(base_url, "sondage refusé : identifiants dans l'URL");
    }
    match u.host_str() {
        Some(h) if is_loopback_host(h) => {}
        _ => return fail(base_url, "sondage refusé : hôte non loopback (127.0.0.1, localhost, [::1] uniquement)"),
    }
    // URL reconstruite depuis l'URL analysée (sans requête ni fragment) : pas de concaténation de chaînes.
    let mut probe_url = u.clone();
    probe_url.set_query(None);
    probe_url.set_fragment(None);
    let path = format!("{}/api/tags", u.path().trim_end_matches('/'));
    probe_url.set_path(&path);
    let url = probe_url.to_string();
    let agent = ureq::AgentBuilder::new()
        .redirects(0)
        .timeout_connect(timeout)
        .timeout(timeout)
        .user_agent("vault-keeper")
        .resolver(LoopbackResolver)
        .build();
    let body = match agent.get(&url).call() {
        Ok(r) => r.into_string().unwrap_or_default(),
        Err(ureq::Error::Status(st, _)) => return fail(base_url, format!("HTTP {st}")),
        Err(ureq::Error::Transport(t)) => return fail(base_url, format!("injoignable : {t}")),
    };
    let v: serde_json::Value = match serde_json::from_str(&body) {
        Ok(v) => v,
        Err(_) => return fail(base_url, "réponse non JSON (ce n'est pas Ollama ?)"),
    };
    let models = v
        .get("models")
        .and_then(|m| m.as_array())
        .map(|a| a.iter().filter_map(|m| m.get("name").and_then(|n| n.as_str()).map(String::from)).collect())
        .unwrap_or_default();
    OllamaProbe { base_url: base_url.into(), reachable: true, models, error: None }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    fn serve(reply: String) -> (String, Arc<AtomicUsize>) {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        let hits = Arc::new(AtomicUsize::new(0));
        let h = hits.clone();
        std::thread::spawn(move || {
            for s in l.incoming().flatten() {
                let mut s = s;
                h.fetch_add(1, Ordering::SeqCst);
                let mut buf = [0u8; 2048];
                let _ = s.read(&mut buf);
                let _ = s.write_all(reply.as_bytes());
            }
        });
        (url, hits)
    }

    #[test]
    fn probe_parses_models() {
        let body = r#"{"models":[{"name":"qwen3:4b"},{"name":"llama3.2:3b"}]}"#;
        let reply = format!(
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        );
        let (url, hits) = serve(reply);
        let p = probe_ollama(&url, Duration::from_secs(2));
        assert!(p.reachable, "{:?}", p.error);
        assert_eq!(p.models, vec!["qwen3:4b", "llama3.2:3b"]);
        assert_eq!(hits.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn probe_does_not_follow_redirects() {
        let (url, _) =
            serve("HTTP/1.1 302 Found\r\nlocation: http://example.com/\r\ncontent-length: 0\r\nconnection: close\r\n\r\n".into());
        let p = probe_ollama(&url, Duration::from_secs(2));
        assert!(!p.reachable);
    }

    #[test]
    fn probe_url_is_built_from_parsed_url_even_with_query() {
        // `http://127.0.0.1:PORT?x` : la requête ne doit pas se retrouver dans le chemin.
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            if let Some(mut s) = l.incoming().flatten().next() {
                let mut buf = [0u8; 2048];
                let n = s.read(&mut buf).unwrap_or(0);
                let _ = tx.send(String::from_utf8_lossy(&buf[..n]).lines().next().unwrap_or("").to_string());
                let body = r#"{"models":[]}"#;
                let _ =
                    s.write_all(format!("HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).as_bytes());
            }
        });
        let p = probe_ollama(&format!("http://127.0.0.1:{port}?x"), Duration::from_secs(2));
        assert!(p.reachable, "{:?}", p.error);
        let line = rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(line, "GET /api/tags HTTP/1.1");
    }

    #[test]
    fn probe_unreachable_is_reported() {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        drop(l);
        let p = probe_ollama(&url, Duration::from_millis(500));
        assert!(!p.reachable && p.error.is_some());
    }

    #[test]
    fn non_loopback_is_refused_without_connecting() {
        // Un faux serveur sur la boucle locale prouve qu'aucune connexion n'est faite
        // quand l'URL vise autre chose (https, hôte distant, IP privée, identifiants).
        let (url, hits) = serve("HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\n{}".into());
        let port = url.rsplit(':').next().unwrap().to_string();
        for bad in [
            "http://example.com:11434".to_string(),
            "http://192.168.1.10:11434".to_string(),
            "http://10.0.0.1".to_string(),
            "http://0.0.0.0:11434".to_string(),
            format!("https://127.0.0.1:{port}"),
            format!("http://user:pw@127.0.0.1:{port}"),
            "pas une url".to_string(),
        ] {
            let p = probe_ollama(&bad, Duration::from_secs(1));
            assert!(!p.reachable && p.error.is_some(), "{bad}");
        }
        assert_eq!(hits.load(Ordering::SeqCst), 0);
    }
}
