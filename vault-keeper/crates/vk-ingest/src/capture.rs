//! Capture des sessions d'agents : analyse d'un transcript Claude Code (JSONL),
//! rendu pour le LLM, décision « faut-il extraire ? » et détection du projet.
//!
//! Port de `kb/capture.py` (V1). Aucune écriture ; seule lecture du FS :
//! [`project_of`] remonte les dossiers pour trouver un `.git` (sans sous-process).

use regex::Regex;
use serde_json::Value;
use std::path::Path;
use std::sync::OnceLock;
use vk_config::CaptureCfg;

/// Texte de l'IA tronqué au-delà de ce nombre de caractères dans [`render`].
pub const MAX_ASSISTANT_CHARS: usize = 2500;
/// Longueur max d'une description d'outil (`nom commande`).
const MAX_TOOL_CHARS: usize = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    /// Index (0-based) de la ligne du JSONL source : sert de curseur incrémental.
    pub line: usize,
    pub role: Role,
    pub text: String,
    pub tools: Vec<String>,
}

fn reminder_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"(?s)<system-reminder>.*?</system-reminder>").expect("regex"))
}

fn command_open_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"<(command-[\w-]+|local-command-stdout)>").expect("regex"))
}

/// Retire les blocs `<command-*>…</command-*>` et `<local-command-stdout>…</…>`
/// (la crate `regex` n'a pas de référence arrière : on apparie les balises à la main).
fn strip_command_blocks(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(m) = command_open_re().captures(rest) {
        let whole = m.get(0).expect("match");
        let name = &m[1];
        let close = format!("</{name}>");
        match rest[whole.end()..].find(&close) {
            Some(i) => {
                out.push_str(&rest[..whole.start()]);
                rest = &rest[whole.end() + i + close.len()..];
            }
            None => {
                // balise ouvrante sans fermante : on la garde telle quelle et on continue après
                out.push_str(&rest[..whole.end()]);
                rest = &rest[whole.end()..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn clean_text(s: &str) -> String {
    let s = reminder_re().replace_all(s, "");
    strip_command_blocks(&s).trim().to_string()
}

/// Équivalent de `_blocks_text` : (texte, outils).
fn blocks_text(content: &Value, role: Role) -> (String, Vec<String>) {
    let mut texts = vec![];
    let mut tools = vec![];
    let single;
    let blocks: &[Value] = match content {
        Value::String(s) => {
            single = [serde_json::json!({"type": "text", "text": s})];
            &single
        }
        Value::Array(a) => a,
        _ => &[],
    };
    for b in blocks {
        match b.get("type").and_then(Value::as_str) {
            Some("text") => {
                let s = clean_text(b.get("text").and_then(Value::as_str).unwrap_or(""));
                if !s.is_empty() {
                    texts.push(s);
                }
            }
            Some("tool_use") if role == Role::Assistant => {
                let name = b.get("name").and_then(Value::as_str).unwrap_or("?");
                let cmd = b.pointer("/input/command").and_then(Value::as_str).unwrap_or("");
                tools.push(format!("{name} {cmd}").chars().take(MAX_TOOL_CHARS).collect());
            }
            _ => {}
        }
    }
    (texts.join("\n"), tools)
}

/// Analyse un transcript JSONL. Ignore les lignes invalides, les types autres que
/// `user`/`assistant`, les `isSidechain`, et les tours utilisateur ne contenant que
/// des résultats d'outils.
pub fn parse_transcript(jsonl: &str) -> Vec<Turn> {
    let mut turns = vec![];
    for (line, raw) in jsonl.lines().enumerate() {
        let Ok(d) = serde_json::from_str::<Value>(raw) else { continue };
        let ty = d.get("type").and_then(Value::as_str).unwrap_or("");
        if !matches!(ty, "user" | "assistant") || d.get("isSidechain").and_then(Value::as_bool).unwrap_or(false) {
            continue;
        }
        let msg = d.get("message").cloned().unwrap_or(Value::Null);
        let role = match msg.get("role").and_then(Value::as_str).unwrap_or(ty) {
            "assistant" => Role::Assistant,
            _ => Role::User,
        };
        let (text, tools) = blocks_text(msg.get("content").unwrap_or(&Value::Null), role);
        if text.is_empty() && tools.is_empty() {
            continue;
        }
        if role == Role::User && text.is_empty() {
            continue; // résultats d'outils
        }
        turns.push(Turn { line, role, text, tools });
    }
    turns
}

/// Texte pour le LLM : étiquettes `### UTILISATEUR` / `### IA`, texte de l'IA
/// tronqué à 2500 caractères, outils listés ; on garde la **fin** si > `max_chars`.
pub fn render(turns: &[Turn], max_chars: usize) -> String {
    let parts: Vec<String> = turns
        .iter()
        .map(|t| {
            let who = if t.role == Role::User { "UTILISATEUR" } else { "IA" };
            let mut body = t.text.clone();
            if t.role == Role::Assistant && body.chars().count() > MAX_ASSISTANT_CHARS {
                body = body.chars().take(MAX_ASSISTANT_CHARS).collect::<String>() + " […]";
            }
            if !t.tools.is_empty() {
                body.push_str(&format!("\n(outils : {})", t.tools.iter().take(6).cloned().collect::<Vec<_>>().join(" | ")));
            }
            format!("### {who}\n{body}")
        })
        .collect();
    let s = parts.join("\n\n");
    let n = s.chars().count();
    if n > max_chars {
        s.chars().skip(n - max_chars).collect()
    } else {
        s
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaptureDecision {
    /// Extraire des faits ?
    pub facts: bool,
    /// Produire un récap de session ?
    pub recap: bool,
    pub new_user_turns: usize,
    pub new_chars: usize,
    pub milestone: bool,
}

impl CaptureDecision {
    /// Y a-t-il quelque chose à envoyer au LLM ?
    pub fn any(&self) -> bool {
        self.facts || self.recap
    }
}

/// Logique V1 : seuils de tours / caractères, évènements « majeurs »
/// (`PreCompact`, `SessionEnd`), jalons repérés dans les commandes d'outils.
pub fn decide(event: &str, new_turns: &[Turn], total_user_turns: usize, cfg: &CaptureCfg, force_recap: bool) -> CaptureDecision {
    let new_user_turns = new_turns.iter().filter(|t| t.role == Role::User).count();
    let new_chars: usize = new_turns.iter().map(|t| t.text.chars().count()).sum();
    let tools_blob = new_turns.iter().flat_map(|t| t.tools.iter()).cloned().collect::<Vec<_>>().join(" ");
    let milestone = cfg.milestone_patterns.iter().any(|p| !p.is_empty() && tools_blob.contains(p.as_str()));
    let big = matches!(event, "PreCompact" | "SessionEnd");
    let facts = new_user_turns >= cfg.min_new_user_turns || new_chars >= cfg.min_new_chars || (big && new_user_turns >= 1);
    let recap = force_recap || (big && total_user_turns >= cfg.recap_min_user_turns) || (milestone && new_user_turns >= 2);
    CaptureDecision { facts, recap, new_user_turns, new_chars, milestone }
}

/// Dossier temporaire (système ou conventionnel).
fn is_temp_dir(p: &Path) -> bool {
    let tmp = std::env::temp_dir();
    let tmp = tmp.canonicalize().unwrap_or(tmp);
    p.starts_with(&tmp) || p.starts_with("/tmp") || p.starts_with("/var/tmp") || p.starts_with("/private/var/folders")
}

/// Projet d'une session : dossier du plus proche ancêtre contenant `.git`
/// (dossier ou fichier de worktree), sinon le dernier segment du `cwd`.
/// Chaîne vide si éphémère (vide, « scratch », dossier temporaire).
pub fn project_of(cwd: &str) -> String {
    let cwd = cwd.trim();
    if cwd.is_empty() || cwd.to_lowercase().contains("scratch") {
        return String::new();
    }
    let p = Path::new(cwd);
    let root = p.ancestors().find(|a| a.join(".git").exists()).unwrap_or(p);
    let name = root.file_name().and_then(|n| n.to_str()).unwrap_or("").to_string();
    if name.is_empty() || name.to_lowercase().contains("scratch") || is_temp_dir(root) {
        return String::new();
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(ty: &str, content: Value) -> String {
        serde_json::json!({"type": ty, "message": {"role": ty, "content": content}}).to_string()
    }

    fn fixture() -> String {
        let mut v = vec![
            line("user", serde_json::json!("<system-reminder>ignore moi</system-reminder>Corrige le bug du worker")),
            line(
                "assistant",
                serde_json::json!([
                    {"type": "text", "text": "Je regarde."},
                    {"type": "tool_use", "name": "Bash", "input": {"command": "cargo test"}}
                ]),
            ),
            line("user", serde_json::json!([{"type": "tool_result", "content": "ok"}])),
            "pas du json".to_string(),
            serde_json::json!({"type": "assistant", "isSidechain": true, "message": {"role": "assistant", "content": "sous-agent"}})
                .to_string(),
            serde_json::json!({"type": "summary", "summary": "x"}).to_string(),
            line(
                "user",
                serde_json::json!([{"type": "text", "text": "<command-name>/clear</command-name>\n<local-command-stdout>bruit</local-command-stdout>merci, commit"}]),
            ),
            line("assistant", serde_json::json!([{"type": "tool_use", "name": "Bash", "input": {"command": "git commit -m fix"}}])),
        ];
        v.push(String::new());
        v.join("\n")
    }

    #[test]
    fn parses_with_v1_rules() {
        let t = parse_transcript(&fixture());
        assert_eq!(t.len(), 4);
        assert_eq!(t[0].text, "Corrige le bug du worker");
        assert_eq!(t[0].line, 0);
        assert_eq!(t[1].tools, vec!["Bash cargo test"]);
        assert_eq!(t[1].line, 1);
        // la ligne 2 (tool_result seul), 3 (invalide), 4 (sidechain), 5 (summary) sont sautées
        assert_eq!(t[2].line, 6);
        assert_eq!(t[2].text, "merci, commit");
        assert_eq!(t[3].tools, vec!["Bash git commit -m fix"]);
        assert_eq!(t[3].text, "");
    }

    #[test]
    fn render_labels_truncation_and_tail() {
        let t = parse_transcript(&fixture());
        let r = render(&t, 10_000);
        assert!(r.starts_with("### UTILISATEUR\nCorrige"));
        assert!(r.contains("### IA\nJe regarde.\n(outils : Bash cargo test)"));
        let long = Turn { line: 0, role: Role::Assistant, text: "é".repeat(3000), tools: vec![] };
        let r = render(&[long], 100_000);
        assert!(r.ends_with(" […]") && r.chars().count() < 2600);
        let r = render(&t, 40);
        assert_eq!(r.chars().count(), 40);
        assert!(r.ends_with("git commit -m fix)"));
    }

    #[test]
    fn decide_thresholds_and_milestone() {
        let cfg = CaptureCfg::default();
        let t = parse_transcript(&fixture());
        let d = decide("Stop", &t, 2, &cfg, false);
        assert!(d.milestone && d.new_user_turns == 2);
        // jalon + 2 tours ⇒ récap, mais pas de faits sous les seuils
        assert!(d.recap && !d.facts);
        let d = decide("SessionEnd", &t[..1], 1, &cfg, false);
        assert!(d.facts && !d.recap);
        let d = decide("SessionEnd", &t, 4, &cfg, false);
        assert!(d.facts && d.recap);
        let d = decide("Stop", &t[..1], 1, &cfg, true);
        assert!(!d.facts && d.recap);
        let big = Turn { line: 9, role: Role::Assistant, text: "x".repeat(3000), tools: vec![] };
        assert!(decide("Stop", &[big], 1, &cfg, false).facts);
        let three: Vec<Turn> = (0..3).map(|i| Turn { line: i, role: Role::User, text: "a".into(), tools: vec![] }).collect();
        assert!(decide("Stop", &three, 3, &cfg, false).facts);
    }

    #[test]
    fn project_detection() {
        let d = tempfile::tempdir_in(std::env::current_dir().unwrap()).unwrap();
        let repo = d.path().join("mon-depot");
        let sub = repo.join("src/deep");
        std::fs::create_dir_all(&sub).unwrap();
        std::fs::create_dir_all(repo.join(".git")).unwrap();
        assert_eq!(project_of(sub.to_str().unwrap()), "mon-depot");
        assert_eq!(project_of(repo.to_str().unwrap()), "mon-depot");
        // aucun `.git` parmi les ancêtres : dernier segment du cwd
        assert_eq!(project_of("/zz-inexistant/sans-git"), "sans-git");
        assert_eq!(project_of(""), "");
        assert_eq!(project_of("/home/u/scratch-workspaces/x"), "");
        assert_eq!(project_of("/tmp/abc"), "");
    }
}
