//! Étape `Redact` : masque les secrets **avant** tout envoi à un LLM et avant
//! toute écriture dérivée. Le texte masqué est ce qui part ; l'original reste
//! local (archive brute). Les logs passent par le même `scrub()`.

use regex::Regex;

pub const MASK: &str = "[secret masqué]";

/// Motifs intégrés (repris de `kb/config.json` → `secrets_regex`, enrichis).
pub const BUILTIN: &[(&str, &str)] = &[
    ("iban_be", r"\bBE\d{2}[ ]?\d{4}[ ]?\d{4}[ ]?\d{4}\b"),
    ("iban", r"\b[A-Z]{2}\d{2}(?:[ ]?[A-Z0-9]{4}){3,7}(?:[ ]?[A-Z0-9]{1,3})?\b"),
    ("registre_national_be", r"\b\d{2}\.\d{2}\.\d{2}-\d{3}\.\d{2}\b"),
    ("anthropic_key", r"sk-ant-[A-Za-z0-9_-]{20,}"),
    ("openai_key", r"sk-(?:proj-)?[A-Za-z0-9_-]{20,}"),
    ("github_token", r"gh[pousr]_[A-Za-z0-9]{30,}"),
    ("github_pat", r"github_pat_[A-Za-z0-9_]{40,}"),
    ("aws_access_key", r"\bAKIA[0-9A-Z]{16}\b"),
    ("aws_sts_key", r"\bASIA[0-9A-Z]{16}\b"),
    ("google_api_key", r"\bAIza[0-9A-Za-z_-]{35}\b"),
    ("slack_token", r"xox[baprs]-[A-Za-z0-9-]{10,}"),
    ("jwt", r"eyJ[A-Za-z0-9_-]{20,}\.[A-Za-z0-9_-]{20,}\.[A-Za-z0-9_-]{10,}"),
    ("bearer_token", r"(?i)authorization\s*:\s*bearer\s+\S{12,}"),
    ("url_credentials", r#"[a-zA-Z][a-zA-Z0-9+.-]*://[^:\s/@"']+:[^@\s/"']+@"#),
    (
        "assignment",
        r##"(?i)(?:password|mot de passe|passwd|api[_-]?key|secret|token)["']?\s*[:=]\s*(?:"[^"\r\n]{8,}"|'[^'\r\n]{8,}'|[^\s"'`]{8,})"##,
    ),
    ("private_key", r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----[\s\S]*?(?:-----END [A-Z0-9 ]*PRIVATE KEY(?: BLOCK)?-----|\z)"),
    ("credit_card", r"\b(?:\d[ -]?){13,19}\b"),
];

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Finding {
    pub kind: String,
    /// 4 premiers caractères seulement, jamais le secret complet.
    pub preview: String,
}

#[derive(Debug, Clone)]
pub struct Redactor {
    rules: Vec<(String, Regex)>,
    entropy: bool,
}

impl Default for Redactor {
    fn default() -> Self {
        Self::new(&[], true)
    }
}

fn luhn_ok(digits: &str) -> bool {
    let ds: Vec<u32> = digits.chars().filter_map(|c| c.to_digit(10)).collect();
    if ds.len() < 13 {
        return false;
    }
    let sum: u32 = ds
        .iter()
        .rev()
        .enumerate()
        .map(|(i, &d)| {
            if i % 2 == 1 {
                let x = d * 2;
                if x > 9 {
                    x - 9
                } else {
                    x
                }
            } else {
                d
            }
        })
        .sum();
    sum.is_multiple_of(10)
}

fn shannon(s: &str) -> f64 {
    let mut counts = std::collections::HashMap::new();
    for c in s.chars() {
        *counts.entry(c).or_insert(0usize) += 1;
    }
    let n = s.chars().count() as f64;
    counts
        .values()
        .map(|&c| {
            let p = c as f64 / n;
            -p * p.log2()
        })
        .sum()
}

impl Redactor {
    /// `extra` : motifs utilisateur (déjà validés par `vk-config`). Un motif
    /// invalide est ignoré plutôt que de bloquer le pipeline.
    pub fn new(extra: &[String], entropy: bool) -> Self {
        let mut rules: Vec<(String, Regex)> = BUILTIN.iter().filter_map(|(k, p)| Regex::new(p).ok().map(|r| (k.to_string(), r))).collect();
        for (i, p) in extra.iter().enumerate() {
            if let Ok(r) = Regex::new(p) {
                rules.push((format!("user_{i}"), r));
            }
        }
        Self { rules, entropy }
    }

    pub fn redact(&self, text: &str) -> (String, Vec<Finding>) {
        let mut out = text.to_string();
        let mut found = vec![];
        for (kind, re) in &self.rules {
            let mut hits = vec![];
            let replaced = re.replace_all(&out, |c: &regex::Captures<'_>| {
                let m = c.get(0).map(|m| m.as_str()).unwrap_or("");
                if kind == "credit_card" && !luhn_ok(m) {
                    return m.to_string();
                }
                hits.push(Finding { kind: kind.clone(), preview: m.chars().take(4).collect::<String>() + "…" });
                MASK.to_string()
            });
            out = replaced.into_owned();
            found.extend(hits);
        }
        if self.entropy {
            static ENTROPY_RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
            let tok = ENTROPY_RE.get_or_init(|| Regex::new(r"[A-Za-z0-9+/_=-]{32,}").expect("regex"));
            let mut hits = vec![];
            let replaced = tok.replace_all(&out, |c: &regex::Captures<'_>| {
                let m = &c[0];
                let has_upper = m.chars().any(|c| c.is_ascii_uppercase());
                let has_lower = m.chars().any(|c| c.is_ascii_lowercase());
                let has_digit = m.chars().any(|c| c.is_ascii_digit());
                if has_upper && has_lower && has_digit && shannon(m) > 4.2 {
                    hits.push(Finding { kind: "high_entropy".into(), preview: m.chars().take(4).collect::<String>() + "…" });
                    MASK.to_string()
                } else {
                    m.to_string()
                }
            });
            out = replaced.into_owned();
            found.extend(hits);
        }
        (out, found)
    }

    /// Version sans rapport, pour les logs.
    pub fn scrub(&self, text: &str) -> String {
        self.redact(text).0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_known_secrets() {
        let r = Redactor::default();
        let samples = [
            "clé sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789",
            "token ghp_abcdefghijklmnopqrstuvwxyzABCDEFGHIJ",
            "AKIAABCDEFGHIJKLMNOP",
            "IBAN BE68 5390 0754 7034",
            "NN 85.07.30-033.61",
            "password = hunter2hunter2!",
            "-----BEGIN RSA PRIVATE KEY-----\nMIIEow\n-----END RSA PRIVATE KEY-----",
            "carte 4111 1111 1111 1111",
            "AIzaSyA1234567890abcdefghijklmnopqrstuv",
        ];
        for s in samples {
            let (out, f) = r.redact(s);
            assert!(out.contains(MASK), "non masqué : {s} → {out}");
            assert!(!f.is_empty());
            for fi in &f {
                assert!(fi.preview.chars().count() <= 5);
            }
        }
    }

    #[test]
    fn masks_extended_secret_formats() {
        let r = Redactor::default();
        let cases = [
            (r#"{"password": "my_secret_pass_123"}"#, "my_secret_pass_123"),
            ("password = P@ssw0rd!2026#Secret", "P@ssw0rd!2026#Secret"),
            ("-----BEGIN PGP PRIVATE KEY BLOCK-----\nlQOYBFtestkey\n-----END PGP PRIVATE KEY BLOCK-----", "lQOYBFtestkey"),
            ("postgres://admin:S3cr3t!Pass@db.internal:5432/prod", "S3cr3t!Pass"),
            ("Authorization: Bearer opaque_token_9876543210", "opaque_token_9876543210"),
            ("clé temporaire ASIAIOSFODNN7EXAMPLE ici", "ASIAIOSFODNN7EXAMPLE"),
        ];
        for (input, secret) in cases {
            let (out, findings) = r.redact(input);
            assert!(out.contains(MASK), "non masqué : {input} → {out}");
            assert!(!out.contains(secret), "secret résiduel : {input} → {out}");
            assert!(!findings.is_empty(), "aucun finding pour {input}");
        }
        // Faux positifs : URL normale avec port et @ dans le chemin non masquée
        let safe_url = "https://example.com:8080/users/@alice";
        assert_eq!(r.redact(safe_url).0, safe_url);
    }

    #[test]
    fn keeps_normal_text() {
        let r = Redactor::default();
        let t = "Le théorème de Pythagore : a² + b² = c². Commit 3e1d1df. Numéro 12345.";
        assert_eq!(r.redact(t).0, t);
        // un hash hex (entropie ≤ 4) n'est pas masqué
        let sha = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        assert_eq!(r.redact(sha).0, sha);
        // un numéro qui ne passe pas Luhn n'est pas une carte
        assert_eq!(r.redact("1234 5678 9012 3456").0, "1234 5678 9012 3456");
    }

    #[test]
    fn entropy_detector() {
        let r = Redactor::default();
        let (out, f) = r.redact("x Zk3pQ9vL2mN8rT5wY1cB7dF4gH6jK0aXs y");
        assert!(out.contains(MASK), "{out}");
        assert_eq!(f[0].kind, "high_entropy");
        let r2 = Redactor::new(&[], false);
        assert!(!r2.redact("Zk3pQ9vL2mN8rT5wY1cB7dF4gH6jK0aXs").0.contains(MASK));
    }

    #[test]
    fn user_patterns() {
        let r = Redactor::new(&["(?i)dossier n°\\s*\\d+".into(), "([".into()], false);
        assert!(r.redact("Dossier n° 4242").0.contains(MASK));
    }
}
