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
    rm_cmd: Regex,
    rm_target: Regex,
    push: Regex,
    push_force: Regex,
    lease: Regex,
    simple: Vec<Regex>,
}

fn patterns() -> &'static Patterns {
    static P: OnceLock<Patterns> = OnceLock::new();
    P.get_or_init(|| {
        let git_flags = format!(r#"(?:(?:(?:-[Cc]|--git-dir|--work-tree)[{WS}=]+(?:"[^"]*"|'[^']*'|[^\s]+)|--no-pager)[{WS}]+)*"#);
        Patterns {
            // .env, .env.local, .env.production.local… ; seul un suffixe exact example/sample/template/dist est exclu.
            env: re(&format!(r#"(?:^|[/"'{WS}=<>({{,`])\.env(?:\.([A-Za-z0-9_.-]+))?(?:$|[/"'{WS};|&)<>{{}},`])"#)),
            env_blocked_suffix: re(r"^(?:example|sample|template|dist)$"),
            ssh_key: re(&format!(r#"(?:^|[/{WS}"'])(?:id_rsa|id_ed25519|id_ecdsa)\b"#)),
            pub_ext: re(r"^\.pub"),
            key_ext: re(&format!(r#"\.(?:pem|p12|pfx|key)(?:$|[{WS}"';|&)<>])"#)),
            cred_json: re(&format!(r#"(?:^|[/{WS}"'])(?:credentials|secrets|service-account)[\w-]*\.json\b"#)),
            codex_aws: re(r"\.codex/auth\.json|\.aws/credentials"),
            ssh_dir: re(&format!(r#"\.ssh(?:/|$|[{WS}"';|&<>])"#)),
            ssh_allowed: re(&format!(r#"^(?:known_hosts(?:\.old)?|config|[\w.-]+\.pub)(?:$|[{WS}"';|&<>])"#)),
            rm_cmd: re(&format!(r"\brm[{WS}]+")),
            rm_target: re(r#"^["']?(?:/\*|/|~|\$\{?HOME\}?|\.\.|\*|/Users)(?:$|/|["']$)"#),
            push: re(&format!(r"\bgit[{WS}]+{git_flags}push\b")),
            push_force: re(&format!(r"[{WS}](?:--force|-[a-zA-Z]*f[a-zA-Z]*)\b")),
            lease: re(r"^-with-lease"),
            simple: [
                format!(r"\bgit[{WS}]+{git_flags}reset[{WS}]+--hard\b"),
                format!(
                    r"\bgit[{WS}]+{git_flags}clean(?:[{WS}]+[^\n;|&]*?)?[{WS}]+(?:-[a-zA-Z]*f[a-zA-Z]*d[a-zA-Z]*\b|-[a-zA-Z]*d[a-zA-Z]*f[a-zA-Z]*\b|(?:--force|-[a-zA-Z]*f[a-zA-Z]*)\b[^\n;|&]*[{WS}]-[a-zA-Z]*d[a-zA-Z]*\b|-[a-zA-Z]*d[a-zA-Z]*\b[^\n;|&]*[{WS}](?:--force|-[a-zA-Z]*f[a-zA-Z]*)\b)"
                ),
                format!(r"\bDROP[{WS}]+(?:TABLE|DATABASE|SCHEMA)\b"),
                format!(r"\bTRUNCATE[{WS}]+TABLE\b"),
                format!(r"\bmkfs(?:\.\w+)?\b|\bdd[{WS}]+[^\n]*of=/dev/"),
                format!(r"\bsupabase[{WS}]+db[{WS}]+reset\b"),
            ]
            .iter()
            .map(|p| re(p))
            .collect(),
        }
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
    // 5. `.ssh` et `.ssh/` sauf known_hosts(.old), config, *.pub (sans traversée)
    any_match(&p.ssh_dir, blob, |c, rest| !c.get(0).is_some_and(|m| m.as_str().ends_with('/')) || !p.ssh_allowed.is_match(rest))
}

/// `rm` récursif + forcé (drapeaux combinés ou séparés, `--no-preserve-root`, `--`) sur cible dangereuse.
fn is_dangerous_rm(blob: &str) -> bool {
    let p = patterns();
    any_match(&p.rm_cmd, blob, |_, rest| {
        let seg_end = rest.find(['\n', ';', '|', '&', ')']).unwrap_or(rest.len());
        let segment = &rest[..seg_end];
        let mut has_r = false;
        let mut has_f = false;
        let mut after_dashdash = false;
        let mut has_dangerous_target = false;
        for tok in segment.split(|c: char| c.is_whitespace() || ('\x1c'..='\x1f').contains(&c)).filter(|t| !t.is_empty()) {
            if !after_dashdash && tok == "--" {
                after_dashdash = true;
                continue;
            }
            if !after_dashdash && tok.starts_with("--") {
                let lower = tok.to_ascii_lowercase();
                if lower == "--recursive" {
                    has_r = true;
                } else if lower == "--force" {
                    has_f = true;
                }
                continue;
            }
            if !after_dashdash && tok.starts_with('-') && tok.len() > 1 && tok[1..].bytes().all(|b| b.is_ascii_alphabetic()) {
                for b in tok[1..].bytes() {
                    if b == b'r' || b == b'R' {
                        has_r = true;
                    } else if b == b'f' || b == b'F' {
                        has_f = true;
                    }
                }
                continue;
            }
            if p.rm_target.is_match(tok) {
                has_dangerous_target = true;
            }
        }
        has_r && has_f && has_dangerous_target
    })
}

/// Push forcé (`--force` / `-f` ou combiné `-vf`, mais pas `--force-with-lease`), sur la même ligne.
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
    is_dangerous_rm(blob) || is_force_push(blob) || p.simple.iter().any(|r| r.is_match(blob))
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
    let json = if json.is_empty() { "{}" } else { json };
    let nettoye = remplacer_surrogates_isoles(json);
    let Ok(data) = serde_json::from_str::<Value>(&nettoye) else {
        // `json.loads` de Python accepte ce que serde_json refuse (nombres hors bornes…) :
        // sur une entrée non vide illisible, on échoue fermé en analysant le texte brut.
        return check_brut(json);
    };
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

/// Remplace par `\uFFFD` les échappements `\uD800`–`\uDFFF` qui ne forment pas une paire
/// haut + bas valide : `json.loads` de Python les accepte, serde_json les refuse (contournement).
fn remplacer_surrogates_isoles(json: &str) -> String {
    let b = json.as_bytes();
    let hex4 = |i: usize| -> Option<u32> {
        let h = json.get(i..i + 4)?;
        if h.bytes().all(|c| c.is_ascii_hexdigit()) {
            u32::from_str_radix(h, 16).ok()
        } else {
            None
        }
    };
    let mut out = String::with_capacity(json.len());
    let (mut i, mut copie) = (0, 0);
    while i < b.len() {
        if b[i] != b'\\' {
            i += 1;
            continue;
        }
        // Séquence d'échappement : `\\` et `\"` consomment 2 octets, jamais un `\u` factice.
        if b.get(i + 1) == Some(&b'u') {
            if let Some(cu) = hex4(i + 2) {
                let paire = (0xD800..0xDC00).contains(&cu)
                    && b.get(i + 6) == Some(&b'\\')
                    && b.get(i + 7) == Some(&b'u')
                    && hex4(i + 8).is_some_and(|lo| (0xDC00..0xE000).contains(&lo));
                if paire {
                    i += 12;
                    continue;
                }
                if (0xD800..0xE000).contains(&cu) {
                    out.push_str(&json[copie..i]);
                    out.push_str("\\uFFFD");
                    i += 6;
                    copie = i;
                    continue;
                }
            }
        }
        i += 2;
    }
    out.push_str(&json[copie..]);
    out
}

/// Repli quand le JSON est illisible : mêmes contrôles sur le texte brut. Le contrôle
/// destructif ne s'applique que si l'entrée ressemble à une commande (Bash / `command`).
fn check_brut(brut: &str) -> Option<String> {
    if brut.trim().is_empty() {
        return None;
    }
    if is_secret(brut) {
        return Some(
            "[BLOQUÉ par vk guard] Accès à un fichier sensible refusé (entrée illisible). Les .env, clés privées et tokens ne doivent jamais être lus ni affichés.".into(),
        );
    }
    let commande = brut.contains("\"command\"") || brut.contains("Bash") || brut.contains("run_in_terminal");
    if commande && is_destructive(brut) {
        return Some(
            "[BLOQUÉ par vk guard] Commande destructive (entrée illisible). Demande d'abord une confirmation explicite à l'utilisateur."
                .into(),
        );
    }
    None
}

/// Décode des octets potentiellement non UTF-8 de manière tolérante (jamais fail-open).
pub(crate) fn check_bytes(buf: &[u8]) -> Option<String> {
    let text = String::from_utf8_lossy(buf);
    check(&text)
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
    match check_bytes(&buf) {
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
