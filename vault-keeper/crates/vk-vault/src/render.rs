//! Rendu **pur** (sans IO) des opérations d'écriture. Utilisé à l'identique
//! par `vk-plan` (aperçu avant/après) et par `Vault::apply` (écriture réelle),
//! si bien que ce que l'utilisateur voit en revue est exactement ce qui sera écrit.
//! Port de `kb/vaultlib.py` (frontmatter, sections datées, puces anti-doublon).

use regex::Regex;
use std::sync::OnceLock;
use unicode_normalization::UnicodeNormalization;

fn fm_re() -> &'static Regex {
    static R: OnceLock<Regex> = OnceLock::new();
    R.get_or_init(|| Regex::new(r"\A---\r?\n([\s\S]*?)\r?\n---\r?\n?").expect("regex"))
}

/// (champs simples, bloc brut, corps).
pub fn split_frontmatter(text: &str) -> (Vec<(String, String)>, &str, &str) {
    let Some(m) = fm_re().find(text) else {
        return (vec![], "", text);
    };
    let caps = fm_re().captures(text).expect("match");
    let key = Regex::new(r"^([A-Za-z_][\w-]*)\s*:\s*(.*)$").expect("regex");
    let fields = caps[1].lines().filter_map(|l| key.captures(l).map(|c| (c[1].to_string(), c[2].trim().to_string()))).collect();
    (fields, &text[..m.end()], &text[m.end()..])
}

/// Note verrouillée : `vk_lock: true` (ou `kb_lock: true`, hérité de kb).
pub fn is_locked(text: &str) -> bool {
    let (f, _, _) = split_frontmatter(text);
    f.iter().any(|(k, v)| (k == "vk_lock" || k == "kb_lock") && v.trim_matches('"').eq_ignore_ascii_case("true"))
}

fn yaml_value(v: &str) -> String {
    let v = v.replace(['\n', '\r'], " ");
    if v.starts_with('[') && v.ends_with(']') && !v.starts_with("[[") {
        return v; // liste déjà formatée par vk-plan
    }
    let needs_quote = v.is_empty()
        || v.starts_with(char::is_whitespace)
        || v.ends_with(char::is_whitespace)
        || v.chars().any(|c| ":#[]{}&*!|>'\"%@`,".contains(c));
    if needs_quote {
        serde_json::to_string(&v).unwrap_or_else(|_| "\"\"".into())
    } else {
        v
    }
}

/// Clés de frontmatter autorisées : identifiant simple (empêche l'injection YAML).
pub fn valid_fm_key(k: &str) -> bool {
    !k.is_empty() && k.len() <= 40 && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

pub fn build_frontmatter(fields: &[(String, String)]) -> String {
    let mut out = String::from("---\n");
    for (k, v) in fields {
        if valid_fm_key(k) && !v.is_empty() {
            out.push_str(&format!("{k}: {}\n", yaml_value(v)));
        }
    }
    out.push_str("---\n");
    out
}

pub fn touch_updated(text: &str, today: &str) -> String {
    let (_, raw, body) = split_frontmatter(text);
    if raw.is_empty() {
        return text.to_string();
    }
    let re = Regex::new(r"(?m)^updated:.*$").expect("regex");
    let raw2 = if re.is_match(raw) {
        re.replace(raw, format!("updated: {today}").as_str()).into_owned()
    } else {
        let trimmed = raw.trim_end_matches(['\n', '\r']);
        let without = trimmed.strip_suffix("---").unwrap_or(trimmed);
        format!("{without}updated: {today}\n---\n")
    };
    format!("{raw2}{body}")
}

fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn create_note(fields: &[(String, String)], body: &str) -> String {
    format!("{}{}\n", build_frontmatter(fields), body.trim_end())
}

/// Section datée en fin de note ; `None` si le contenu est déjà présent.
pub fn append_section(current: &str, heading: &str, body: &str, today: &str) -> Option<String> {
    let body = body.trim();
    if !body.is_empty() && squash(current).contains(&squash(body)) {
        return None;
    }
    let heading = heading.replace(['\n', '\r'], " ");
    Some(format!("{}\n\n## {heading}\n\n{body}\n", touch_updated(current.trim_end_matches('\n'), today)))
}

fn norm_bullet(s: &str) -> String {
    let re = Regex::new(r"^\s*[-*]\s*(\d{4}-\d{2}-\d{2}\s*[:—-]\s*)?").expect("regex");
    let s = re.replace(s, "");
    let s: String = s.nfc().collect::<String>().to_lowercase();
    let w = Regex::new(r"\W+").expect("regex");
    w.replace_all(&s, " ").trim().to_string()
}

/// Doublon si identique, inclus, ou similarité ≥ `threshold` avec une ligne existante.
pub fn is_duplicate(text: &str, existing: &str, threshold: f64) -> bool {
    let t = norm_bullet(text);
    if t.is_empty() {
        return true;
    }
    existing.lines().any(|line| {
        let e = norm_bullet(line);
        !e.is_empty() && (t == e || e.contains(&t) || strsim::normalized_levenshtein(&t, &e) >= threshold)
    })
}

fn insert_under(text: &str, header: &str, line: &str) -> String {
    if let Some(pos) = text.find(header) {
        let idx = pos + header.len();
        let rest = &text[idx..];
        let end = rest.find("\n## ").map(|n| idx + n).unwrap_or(text.len());
        let (a, b) = text.split_at(end);
        let tail = if end < text.len() { format!("\n{}", b.trim_start_matches('\n')) } else { String::new() };
        format!("{}\n{line}\n{tail}", a.trim_end_matches('\n'))
    } else {
        format!("{}\n\n{header}\n{line}\n", text.trim_end_matches('\n'))
    }
}

/// Puce datée sous `## section` (créée si absente) ; `None` si doublon.
pub fn append_bullet(current: &str, section: &str, bullet: &str, today: &str) -> Option<String> {
    let bullet = bullet.trim().replace(['\n', '\r'], " ");
    // Puce « lien » (`[[cible|titre]]…`) : le doublon se juge sur la cible exacte. La similarité
    // floue confondrait `cours-1` et `cours-2` (chemins presque identiques) et perdrait des entrées.
    if let Some(target) = bullet.strip_prefix("[[").and_then(|b| b.split(['|', ']']).next()) {
        let target = target.trim();
        if !target.is_empty() && (current.contains(&format!("[[{target}]]")) || current.contains(&format!("[[{target}|"))) {
            return None;
        }
    } else if is_duplicate(&bullet, current, 0.82) {
        return None;
    }
    let header = format!("## {}", section.replace(['\n', '\r'], " "));
    let new = insert_under(current, &header, &format!("- {today} : {bullet}"));
    Some(touch_updated(&new, today))
}

/// Ajoute `- [[to|label]]` sous `## Liens` ; `None` si le lien existe déjà.
pub fn add_link(current: &str, to: &str, label: &str) -> Option<String> {
    let to = to.trim().trim_end_matches(".md");
    if current.contains(&format!("[[{to}]]")) || current.contains(&format!("[[{to}|")) {
        return None;
    }
    let label = label.replace(['\n', '\r', '[', ']', '|'], " ");
    let line = if label.trim().is_empty() { format!("- [[{to}]]") } else { format!("- [[{to}|{}]]", label.trim()) };
    Some(insert_under(current, "## Liens", &line))
}

/// Nettoie un titre pour en faire un nom de fichier (port de `slugify`).
pub fn slugify(text: &str, maxlen: usize) -> String {
    let t: String = text.nfc().collect();
    let bad = Regex::new(r#"[\\/:*?"<>|#^\[\]\x00-\x1f]+"#).expect("regex");
    let t = bad.replace_all(&t, " ");
    let t = squash(&t);
    let t = t.trim_matches(|c| c == ' ' || c == '.');
    let cut: String = t.chars().take(maxlen).collect();
    let cut = cut.trim_end().to_string();
    if cut.is_empty() {
        "note".into()
    } else {
        cut
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frontmatter_roundtrip_and_quoting() {
        let fm = build_frontmatter(&[
            ("title".into(), "A: b".into()),
            ("tags".into(), "[x, y]".into()),
            ("bad key".into(), "ignored".into()),
            ("evil".into(), "x\n---\ninjected: true".into()),
        ]);
        assert!(fm.contains("title: \"A: b\""));
        assert!(fm.contains("tags: [x, y]"));
        assert!(!fm.contains("bad key"));
        // le saut de ligne ne peut pas fermer le frontmatter
        assert_eq!(fm.matches("\n---\n").count(), 1);
        let (f, _, _) = split_frontmatter(&format!("{fm}corps"));
        assert!(!f.iter().any(|(k, _)| k == "injected"));
    }

    #[test]
    fn section_dedup_and_updated() {
        let base = "---\ntitle: t\nupdated: 2000-01-01\n---\n# t\n";
        let s = append_section(base, "Ajout", "nouveau   texte", "2026-01-02").unwrap();
        assert!(s.contains("updated: 2026-01-02"));
        assert!(s.ends_with("## Ajout\n\nnouveau   texte\n"));
        assert!(append_section(&s, "Ajout", "nouveau texte", "2026-01-02").is_none());
    }

    #[test]
    fn bullet_dedup() {
        let base = "# t\n\n## Faits\n- 2026-01-01 : Utilise Rust pour le cœur\n\n## Autre\nx\n";
        assert!(append_bullet(base, "Faits", "utilise rust pour le coeur", "2026-01-02").is_none());
        let s = append_bullet(base, "Faits", "Préfère le mode sombre", "2026-01-02").unwrap();
        let faits = s.find("## Faits").unwrap();
        let autre = s.find("## Autre").unwrap();
        let new = s.find("Préfère").unwrap();
        assert!(faits < new && new < autre, "{s}");
        let s2 = append_bullet("# t\n", "Nouvelle", "x y z", "2026-01-02").unwrap();
        assert!(s2.contains("## Nouvelle\n- 2026-01-02 : x y z"));
    }

    #[test]
    fn bullet_lien_juge_sur_la_cible_exacte() {
        let base = "# t\n\n## Docs\n- 2026-01-01 : [[BA1/INFO/Prog/cours-1|cours-1]]\n";
        // Cible presque identique mais différente : ajoutée (pas de doublon flou).
        let s = append_bullet(base, "Docs", "[[BA1/INFO/Prog/cours-2|cours-2]]", "2026-01-02").unwrap();
        assert!(s.contains("cours-2"));
        // Même cible : doublon.
        assert!(append_bullet(&s, "Docs", "[[BA1/INFO/Prog/cours-2|autre titre]]", "2026-01-03").is_none());
    }

    #[test]
    fn link_dedup() {
        let s = add_link("# a\n", "01-Cours/B", "B").unwrap();
        assert!(s.contains("## Liens\n- [[01-Cours/B|B]]"));
        assert!(add_link(&s, "01-Cours/B.md", "autre").is_none());
    }

    #[test]
    fn lock_detection() {
        assert!(is_locked("---\nvk_lock: true\n---\nx"));
        assert!(is_locked("---\nkb_lock: \"true\"\n---\nx"));
        assert!(!is_locked("---\nvk_lock: false\n---\nx"));
        assert!(!is_locked("vk_lock: true"));
    }

    #[test]
    fn slug() {
        assert_eq!(slugify("a/b:c*?d", 70), "a b c d");
        assert_eq!(slugify("../../etc", 70), "etc");
        assert_eq!(slugify("...", 70), "note");
        assert_eq!(slugify(&"x".repeat(100), 10).len(), 10);
    }
}
