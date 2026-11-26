//! `vk guard` : garde-fou PreToolUse de Claude Code (port de `hooks/guard.py`).
//!
//! Chemin rapide : **n'ouvre ni moteur, ni profil, ni base**. Lit le JSON du hook
//! sur stdin (`tool_name`, `tool_input`), bloque (code 2, message sur stderr) l'accès
//! aux fichiers sensibles et les commandes destructives, sinon laisse passer (code 0).
//! JSON invalide, stdin interactif ou entrée inattendue : on laisse passer, comme le script Python.
//!
//! Le crate `regex` n'a ni lookahead ni lookbehind : chaque motif d'origine est réécrit
//! en regex + post-vérification explicite (voir `any_match`), pour un comportement
//! identique (corpus de parité : `guard_tests.rs`, généré depuis `guard.py`).

use regex::Regex;
use serde_json::Value;
use std::io::{IsTerminal, Read};
use std::sync::OnceLock;

/// Espaces au sens de Python (`\s` de `re` inclut aussi U+001C..U+001F).
const WS: &str = r"\s\x1c-\x1f";

fn re(p: &str) -> Regex {
    Regex::new(&format!("(?i){p}")).expect("motif guard valide")
}

/// Vrai s'il existe une occurrence de `re` (cherchée à chaque position de départ possible)
/// pour laquelle `accept(captures, reste_après_match)` est vrai. On avance d'un caractère
/// après chaque candidat rejeté, ce qui reproduit l'exploration d'un moteur à retour arrière
/// (et évite qu'une occurrence consommée masque la suivante).
fn any_match(re: &Regex, hay: &str, accept: impl Fn(&regex::Captures, &str) -> bool) -> bool {
    let mut pos = 0;
    while pos <= hay.len() {
        let Some(c) = re.captures_at(hay, pos) else { return false };
        let m = c.get(0).expect("groupe 0");
        if accept(&c, &hay[m.end()..]) {
            return true;
        }
        let step = hay[m.start()..].chars().next().map_or(1, char::len_utf8);
        pos = m.start() + step;
    }
    false
}

struct Patterns {
    env: Regex,
    env_blocked_suffix: Regex,
    ssh_key: Regex,
    pub_ext: Regex,
    key_ext: Regex,
    cred_json: Regex,
    codex_aws: Regex,
    ssh_dir: Regex,
    ssh_allowed: Regex,
    rm: Regex,
    push: Regex,
    push_force: Regex,
    lease: Regex,
    simple: Vec<Regex>,
}

fn patterns() -> &'static Patterns {
    static P: OnceLock<Patterns> = OnceLock::new();
    P.get_or_init(|| Patterns {
        // .env, .env.local… ; le suffixe example/sample/template/dist est exclu (post-vérif).
        env: re(&format!(r#"(?:^|[/"'{WS}=])\.env(?:\.([A-Za-z0-9_-]+))?(?:$|[/"'{WS};|&)])"#)),
        env_blocked_suffix: re(r"^(?:example|sample|template|dist)\b"),
        ssh_key: re(&format!(r#"(?:^|[/{WS}"'])(?:id_rsa|id_ed25519|id_ecdsa)\b"#)),
        pub_ext: re(r"^\.pub"),
        key_ext: re(&format!(r#"\.(?:pem|p12|pfx|key)(?:$|[{WS}"';|&)])"#)),
        cred_json: re(&format!(r#"(?:^|[/{WS}"'])(?:credentials|secrets|service-account)[\w-]*\.json\b"#)),
        codex_aws: re(r"\.codex/auth\.json|\.aws/credentials"),
        ssh_dir: re(r"\.ssh/"),
        ssh_allowed: re(r"^(?:known_hosts|config\b|[\w.-]+\.pub\b)"),
        rm: re(&format!(
            r"\brm[{WS}]+(?:-[a-zA-Z]*[rR][a-zA-Z]*f|-[a-zA-Z]*f[a-zA-Z]*[rR]|--recursive[{WS}]+--force|--force[{WS}]+--recursive)[{WS}]+(?:/|~|\$HOME|\.\.|\*|/Users)(?:[{WS}]|$|/)"
        )),
        push: re(&format!(r"\bgit[{WS}]+push\b")),
        push_force: re(&format!(r"[{WS}](?:--force|-f)\b")),
        lease: re(r"^-with-lease"),
        simple: [
            format!(r"\bgit[{WS}]+reset[{WS}]+--hard\b"),
            format!(r"\bgit[{WS}]+clean[{WS}]+-[a-zA-Z]*f[a-zA-Z]*d|\bgit[{WS}]+clean[{WS}]+-[a-zA-Z]*d[a-zA-Z]*f"),
            format!(r"\bDROP[{WS}]+(?:TABLE|DATABASE|SCHEMA)\b"),
            format!(r"\bTRUNCATE[{WS}]+TABLE\b"),
            format!(r"\bmkfs(?:\.\w+)?\b|\bdd[{WS}]+[^\n]*of=/dev/"),
            format!(r"\bsupabase[{WS}]+db[{WS}]+reset\b"),
        ]
        .iter()
        .map(|p| re(p))
        .collect(),
    })
}

/// Le blob désigne-t-il un fichier sensible ?
fn is_secret(blob: &str) -> bool {
    let p = patterns();
    // 1. `.env` (sauf .env.example / .sample / .template / .dist)
    if any_match(&p.env, blob, |c, _| c.get(1).is_none_or(|s| !p.env_blocked_suffix.is_match(s.as_str()))) {
        return true;
    }
    // 2. clés SSH privées (pas la `.pub`)
    if any_match(&p.ssh_key, blob, |_, rest| !p.pub_ext.is_match(rest)) {
        return true;
    }
    // 3-4. certificats / clés, fichiers de credentials JSON, auth codex / aws
    if p.key_ext.is_match(blob) || p.cred_json.is_match(blob) || p.codex_aws.is_match(blob) {
        return true;
    }
    // 5. `.ssh/` sauf known_hosts, config, *.pub
    any_match(&p.ssh_dir, blob, |_, rest| !p.ssh_allowed.is_match(rest))
}

/// Push forcé (`--force` / `-f`, mais pas `--force-with-lease`), sur la même ligne.
fn is_force_push(blob: &str) -> bool {
    let p = patterns();
    any_match(&p.push, blob, |c, _| {
        let start = c.get(0).map_or(0, |m| m.end());
        // `[^\n]*\s` : l'espace peut être le `\n` de fin de ligne lui-même.
        let limit = blob[start..].find('\n').map_or(blob.len(), |i| start + i);
        let mut pos = start;
        while pos <= limit {
            let Some(m) = p.push_force.find_at(blob, pos) else { return false };
            if m.start() > limit {
                return false;
            }
            if !p.lease.is_match(&blob[m.end()..]) {
                return true;
            }
            pos = m.start() + blob[m.start()..].chars().next().map_or(1, char::len_utf8);
        }
        false
    })
}

fn is_destructive(blob: &str) -> bool {
    let p = patterns();
    p.rm.is_match(blob) || is_force_push(blob) || p.simple.iter().any(|r| r.is_match(blob))
}

/// Équivalent de `str(x)` de Python pour une valeur JSON (None / True / False / repr).
fn py_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => py_repr(other),
    }
}

fn py_repr(v: &Value) -> String {
    match v {
        Value::Null => "None".into(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => {
            let q = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
            format!("{q}{}{q}", s.replace('\\', "\\\\").replace('\n', "\\n"))
        }
        Value::Array(a) => format!("[{}]", a.iter().map(py_repr).collect::<Vec<_>>().join(", ")),
        Value::Object(o) => format!(
            "{{{}}}",
            o.iter().map(|(k, x)| format!("{}: {}", py_repr(&Value::String(k.clone())), py_repr(x))).collect::<Vec<_>>().join(", ")
        ),
    }
}

/// Analyse le JSON du hook. `Some(message)` = bloquer (code 2), `None` = autoriser.
pub fn check(json: &str) -> Option<String> {
    let data: Value = serde_json::from_str(if json.is_empty() { "{}" } else { json }).ok()?;
    let data = data.as_object()?;
    let tool = data.get("tool_name").map(py_str).unwrap_or_default();
    let tinput = match data.get("tool_input") {
        None | Some(Value::Null) => return None,
        Some(Value::Object(o)) if o.is_empty() => return None,
        Some(Value::Object(o)) => o,
        // `tool_input` d'un type inattendu : le script Python plantait (code 1, non bloquant).
        Some(_) => return None,
    };
    // Seuls les champs qui désignent un fichier ou une commande sont analysés (pas le contenu écrit).
    let blob = ["command", "file_path", "path", "pattern", "notebook_path", "url"]
        .iter()
        .map(|k| tinput.get(*k).map(py_str).unwrap_or_default())
        .filter(|f| !f.is_empty())
        .collect::<Vec<_>>()
        .join("\n");
    if blob.is_empty() {
        return None;
    }
    if is_secret(&blob) {
        return Some(format!(
            "[BLOQUÉ par vk guard] Accès à un fichier sensible refusé ({tool}). Les .env, clés privées et tokens ne doivent jamais être lus ni affichés."
        ));
    }
    if (tool == "Bash" || tool == "mcp__terminal__run_in_terminal" || tinput.contains_key("command")) && is_destructive(&blob) {
        return Some(format!(
            "[BLOQUÉ par vk guard] Commande destructive ({tool}). Demande d'abord une confirmation explicite à l'utilisateur."
        ));
    }
    None
}

/// Point d'entrée de `vk guard` : renvoie le code de sortie (0 autoriser, 2 bloquer).
pub fn run() -> i32 {
    let mut stdin = std::io::stdin();
    if stdin.is_terminal() {
        return 0;
    }
    let mut buf = Vec::new();
    if stdin.read_to_end(&mut buf).is_err() {
        return 0;
    }
    let Ok(text) = String::from_utf8(buf) else { return 0 };
    match check(&text) {
        Some(msg) => {
            eprintln!("{msg}");
            2
        }
        None => 0,
    }
}

#[cfg(test)]
#[path = "guard_tests.rs"]
mod tests;
