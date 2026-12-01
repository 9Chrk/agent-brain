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
/// Gère les scalaires sur une ligne ainsi que les listes YAML multi-lignes (`- item`)
/// courantes dans Obsidian (`tags`, `aliases`, `merged_from`).
pub fn split_frontmatter(text: &str) -> (Vec<(String, String)>, &str, &str) {
    let Some(m) = fm_re().find(text) else {
        return (vec![], "", text);
    };
    let caps = fm_re().captures(text).expect("match");
    static KEY: OnceLock<Regex> = OnceLock::new();
    let key = KEY.get_or_init(|| Regex::new(r"^([A-Za-z_][\w-]*)\s*:\s*(.*)$").expect("regex"));
    let mut fields: Vec<(String, String)> = vec![];
    let mut cur_key: Option<String> = None;
    let mut cur_items: Vec<String> = vec![];

    let flush_list = |fields: &mut Vec<(String, String)>, cur_key: &mut Option<String>, cur_items: &mut Vec<String>| {
        if let Some(k) = cur_key.take() {
            if !cur_items.is_empty() {
                let joined = std::mem::take(cur_items).join(", ");
                fields.push((k, format!("[{joined}]")));
            } else {
                fields.push((k, String::new()));
            }
        }
    };

    for raw_line in caps[1].lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        // Élément de liste indenté (ou au même niveau) rattaché à la clé précédente sans valeur scalaire.
        if cur_key.is_some() {
            if let Some(rest) = trimmed.strip_prefix("- ") {
                let item = rest.trim();
                if !item.is_empty() {
                    cur_items.push(item.to_string());
                }
                continue;
            }
            if trimmed == "-" {
                continue;
            }
            // Ligne de continuation non-liste : on referme la clé en cours.
            flush_list(&mut fields, &mut cur_key, &mut cur_items);
        }
        if let Some(c) = key.captures(raw_line) {
            let k = c[1].to_string();
            let v = c[2].trim().to_string();
            if v.is_empty() {
                cur_key = Some(k);
            } else {
                fields.push((k, v));
            }
        }
    }
    flush_list(&mut fields, &mut cur_key, &mut cur_items);
    (fields, &text[..m.end()], &text[m.end()..])
}

fn unquote_yaml(s: &str) -> &str {
    let t = s.trim();
    if t.len() >= 2 && ((t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\''))) {
        &t[1..t.len() - 1]
    } else {
        t
    }
}

/// Analyse une valeur de liste YAML (`[a, "b, c"]`, `a, b` ou scalaire unique).
pub fn parse_yaml_list(raw: &str) -> Vec<String> {
    let trimmed = raw.trim();
    let inner = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')).unwrap_or(trimmed);
    let mut items = vec![];
    let mut buf = String::new();
    let mut quote: Option<char> = None;
    let mut escape = false;
    for ch in inner.chars() {
        if escape {
            buf.push(ch);
            escape = false;
            continue;
        }
        if let Some(q) = quote {
            if ch == '\\' && q == '"' {
                escape = true;
            } else if ch == q {
                quote = None;
            } else {
                buf.push(ch);
            }
            continue;
        }
        match ch {
            '"' | '\'' => quote = Some(ch),
            ',' => {
                let v = unquote_yaml(&buf).trim().to_string();
                if !v.is_empty() {
                    items.push(v);
                }
                buf.clear();
            }
            _ => buf.push(ch),
        }
    }
    let last = unquote_yaml(&buf).trim().to_string();
    if !last.is_empty() {
        items.push(last);
    }
    items
}

/// Extrait les `#tags` Obsidian dans le corps Markdown (hors blocs de code et URLs).
pub fn extract_inline_tags(body: &str) -> Vec<String> {
    static TAG: OnceLock<Regex> = OnceLock::new();
    let re = TAG.get_or_init(|| Regex::new(r"(?:^|[\s(\[])#([A-Za-zÀ-ÖØ-öø-ÿ][A-Za-zÀ-ÖØ-öø-ÿ0-9_/-]{1,48})").expect("regex"));
    let mut out = vec![];
    let mut in_fence = false;
    for line in body.lines() {
        let t = line.trim_start();
        if t.starts_with("```") || t.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence || t.starts_with('#') && t.chars().nth(1).is_some_and(|c| c == ' ' || c == '#') {
            continue;
        }
        // Retire les segments de code inline `...` pour éviter les faux positifs.
        let mut clean = String::with_capacity(line.len());
        let mut in_code = false;
        for ch in line.chars() {
            if ch == '`' {
                in_code = !in_code;
            } else if !in_code {
                clean.push(ch);
            }
        }
        for c in re.captures_iter(&clean) {
            let tag = c[1].trim_end_matches('/').to_string();
            // Ignore les couleurs hexadécimales (#fff, #a1b2c3).
            if (tag.len() == 3 || tag.len() == 6) && tag.chars().all(|x| x.is_ascii_hexdigit()) {
                continue;
            }
            if !tag.is_empty() && !out.iter().any(|existing: &String| existing.eq_ignore_ascii_case(&tag)) {
                out.push(tag);
            }
        }
    }
    out
}

/// Métadonnées structurées extraites d'une note Markdown (frontmatter + corps).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteMeta {
    pub title: String,
    pub note_type: Option<String>,
    pub tags: Vec<String>,
    pub aliases: Vec<String>,
}

/// Extrait titre, type, tags (frontmatter + inline `#tags`) et alias d'une note.
pub fn extract_meta(rel: &str, text: &str) -> NoteMeta {
    let (fields, _, body) = split_frontmatter(text);
    let get = |k: &str| fields.iter().find(|(key, _)| key == k).map(|(_, v)| v.as_str());
    let title = get("title")
        .map(unquote_yaml)
        .filter(|t| !t.is_empty())
        .map(String::from)
        .unwrap_or_else(|| rel.trim_end_matches(".md").rsplit('/').next().unwrap_or(rel).to_string());
    let note_type = get("type").map(unquote_yaml).filter(|t| !t.is_empty()).map(String::from);
    let mut tags: Vec<String> = get("tags")
        .map(parse_yaml_list)
        .unwrap_or_default()
        .into_iter()
        .map(|t| t.trim_start_matches('#').trim().to_string())
        .filter(|t| !t.is_empty())
        .collect();
    for inline in extract_inline_tags(body) {
        if !tags.iter().any(|t| t.eq_ignore_ascii_case(&inline)) {
            tags.push(inline);
        }
    }
    let aliases = get("aliases").or_else(|| get("alias")).map(parse_yaml_list).unwrap_or_default();
    NoteMeta { title, note_type, tags, aliases }
}

/// Note verrouillée : `vk_lock: true` (ou `kb_lock: true`, hérité de kb).
pub fn is_locked(text: &str) -> bool {
    let (f, _, _) = split_frontmatter(text);
    f.iter().any(|(k, v)| (k == "vk_lock" || k == "kb_lock") && v.trim_matches('"').eq_ignore_ascii_case("true"))
}

fn is_yaml_list_key(k: &str) -> bool {
    matches!(k, "tags" | "aliases")
}

fn is_yaml_number(s: &str) -> bool {
    let body = s.strip_prefix(['+', '-']).unwrap_or(s);
    if body.is_empty() {
        return false;
    }
    let lower = body.to_ascii_lowercase();
    if matches!(lower.as_str(), ".inf" | ".nan") {
        return true;
    }
    if let Some(hex) = lower.strip_prefix("0x") {
        return !hex.is_empty() && hex.bytes().all(|b| b.is_ascii_hexdigit() || b == b'_') && hex.bytes().any(|b| b.is_ascii_hexdigit());
    }
    if let Some(oct) = lower.strip_prefix("0o") {
        return !oct.is_empty()
            && oct.bytes().all(|b| (b'0'..=b'7').contains(&b) || b == b'_')
            && oct.bytes().any(|b| (b'0'..=b'7').contains(&b));
    }
    if let Some(bin) = lower.strip_prefix("0b") {
        return !bin.is_empty() && bin.bytes().all(|b| b == b'0' || b == b'1' || b == b'_') && bin.bytes().any(|b| b == b'0' || b == b'1');
    }
    if !body.as_bytes()[0].is_ascii_digit() && body.as_bytes()[0] != b'.' {
        return false;
    }
    let cleaned: String = body.chars().filter(|&c| c != '_').collect();
    !cleaned.is_empty() && cleaned.parse::<f64>().is_ok()
}

fn yaml_string(v: &str) -> String {
    let v = v.replace(['\n', '\r'], " ");
    let lower = v.to_ascii_lowercase();
    let is_bool_or_null = matches!(lower.as_str(), "true" | "false" | "yes" | "no" | "on" | "off" | "y" | "n" | "null" | "~");
    let needs_quote = v.is_empty()
        || v.starts_with(char::is_whitespace)
        || v.ends_with(char::is_whitespace)
        || v.starts_with('-')
        || v == "..."
        || v.chars().any(|c| ":#[]{}?&*!|>'\"%@`,".contains(c))
        || is_bool_or_null
        || is_yaml_number(&v);
    if needs_quote {
        serde_json::to_string(&v).unwrap_or_else(|_| "\"\"".into())
    } else {
        v
    }
}

fn yaml_value(k: &str, v: &str) -> String {
    let v = v.replace(['\n', '\r'], " ");
    if is_yaml_list_key(k) {
        let trimmed = v.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') && !trimmed.starts_with("[[") {
            let items: Vec<String> = parse_yaml_list(trimmed).into_iter().map(|item| yaml_string(&item)).collect();
            return format!("[{}]", items.join(", "));
        }
    }
    yaml_string(&v)
}

/// Clés de frontmatter autorisées : identifiant simple (empêche l'injection YAML).
pub fn valid_fm_key(k: &str) -> bool {
    !k.is_empty() && k.len() <= 40 && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

pub fn build_frontmatter(fields: &[(String, String)]) -> String {
    let mut out = String::from("---\n");
    for (k, v) in fields {
        if valid_fm_key(k) && !v.is_empty() {
            out.push_str(&format!("{k}: {}\n", yaml_value(k, v)));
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

fn parse_fence_open(line: &str) -> Option<(char, usize)> {
    let spaces = line.bytes().take_while(|&b| b == b' ').count();
    if spaces > 3 {
        return None;
    }
    let rest = &line[spaces..];
    let ch = rest.chars().next()?;
    if ch != '`' && ch != '~' {
        return None;
    }
    let count = rest.bytes().take_while(|&b| b == ch as u8).count();
    if count < 3 {
        return None;
    }
    // CommonMark : une chaîne d'info backtick ne peut pas contenir de backtick.
    if ch == '`' && rest[count..].contains('`') {
        return None;
    }
    Some((ch, count))
}

fn is_fence_close(line: &str, fence_ch: char, min_len: usize) -> bool {
    let spaces = line.bytes().take_while(|&b| b == b' ').count();
    if spaces > 3 {
        return false;
    }
    let rest = &line[spaces..];
    let count = rest.bytes().take_while(|&b| b == fence_ch as u8).count();
    if count < min_len {
        return false;
    }
    rest[count..].bytes().all(|b| b == b' ' || b == b'\t')
}

fn atx_heading_level(line: &str) -> Option<usize> {
    let spaces = line.bytes().take_while(|&b| b == b' ').count();
    if spaces > 3 {
        return None;
    }
    let rest = &line[spaces..];
    let hashes = rest.bytes().take_while(|&b| b == b'#').count();
    if !(1..=6).contains(&hashes) {
        return None;
    }
    let after = &rest[hashes..];
    if after.is_empty() || after.starts_with(' ') || after.starts_with('\t') {
        Some(hashes)
    } else {
        None
    }
}

fn insert_under(text: &str, header: &str, line: &str) -> String {
    let (_, raw_fm, _) = split_frontmatter(text);
    let body_start = raw_fm.len();
    let target = header.trim();

    let mut fence: Option<(char, usize)> = None;
    let mut in_section = false;
    let mut insert_at: Option<usize> = None;

    let mut offset = body_start;
    for raw_line in text[body_start..].split_inclusive('\n') {
        let line_start = offset;
        offset += raw_line.len();
        let content = raw_line.trim_end_matches(['\r', '\n']);

        if let Some((ch, min_len)) = fence {
            if is_fence_close(content, ch, min_len) {
                fence = None;
            }
            continue;
        }
        if let Some(open) = parse_fence_open(content) {
            fence = Some(open);
            continue;
        }

        if let Some(level) = atx_heading_level(content) {
            if !in_section {
                if content.trim() == target {
                    in_section = true;
                }
            } else if level <= 2 {
                insert_at = Some(line_start);
                break;
            }
        }
    }

    if in_section && insert_at.is_none() {
        insert_at = Some(text.len());
    }

    if let Some(end) = insert_at {
        let (a, b) = text.split_at(end);
        let tail = if end < text.len() { format!("\n{}", b.trim_start_matches(['\r', '\n'])) } else { String::new() };
        format!("{}\n{line}\n{tail}", a.trim_end_matches(['\r', '\n']))
    } else {
        format!("{}\n\n{header}\n{line}\n", text.trim_end_matches(['\r', '\n']))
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
        assert!(fm.contains("tags: [x, \"y\"]"), "{fm}");
        assert!(!fm.contains("bad key"));
        // le saut de ligne ne peut pas fermer le frontmatter
        assert_eq!(fm.matches("\n---\n").count(), 1);
        let (f, _, _) = split_frontmatter(&format!("{fm}corps"));
        assert!(!f.iter().any(|(k, _)| k == "injected"));
        let tags_raw = f.iter().find(|(k, _)| k == "tags").map(|(_, v)| v.as_str()).unwrap();
        assert_eq!(parse_yaml_list(tags_raw), vec!["x", "y"]);
    }

    #[test]
    fn frontmatter_strict_scalar_quoting_vs_list_keys() {
        let fm = build_frontmatter(&[
            ("title".into(), "[RFC-1] Spec".into()),
            ("bracket_title".into(), "[a, b]".into()),
            ("b_true".into(), "true".into()),
            ("b_yes".into(), "yes".into()),
            ("b_on".into(), "ON".into()),
            ("b_off".into(), "off".into()),
            ("b_no".into(), "No".into()),
            ("b_y".into(), "Y".into()),
            ("b_n".into(), "n".into()),
            ("n_null".into(), "null".into()),
            ("n_tilde".into(), "~".into()),
            ("num_int".into(), "42".into()),
            ("num_neg".into(), "-7".into()),
            ("num_float".into(), "3.14".into()),
            ("num_hex".into(), "0x10".into()),
            ("num_oct".into(), "0o755".into()),
            ("num_inf".into(), ".inf".into()),
            ("num_nan".into(), ".NaN".into()),
            ("lead_dash".into(), "- item".into()),
            ("lead_q".into(), "? key".into()),
            ("created".into(), "2026-01-01".into()),
            ("tags".into(), "[maths, cours-moc, true, 42, \"a: b\"]".into()),
            ("aliases".into(), "[INFO-F-101, \"[RFC-1]\", null]".into()),
        ]);
        for expected in [
            "title: \"[RFC-1] Spec\"",
            "bracket_title: \"[a, b]\"",
            "b_true: \"true\"",
            "b_yes: \"yes\"",
            "b_on: \"ON\"",
            "b_off: \"off\"",
            "b_no: \"No\"",
            "b_y: \"Y\"",
            "b_n: \"n\"",
            "n_null: \"null\"",
            "n_tilde: \"~\"",
            "num_int: \"42\"",
            "num_neg: \"-7\"",
            "num_float: \"3.14\"",
            "num_hex: \"0x10\"",
            "num_oct: \"0o755\"",
            "num_inf: \".inf\"",
            "num_nan: \".NaN\"",
            "lead_dash: \"- item\"",
            "lead_q: \"? key\"",
            "created: 2026-01-01",
            "tags: [maths, cours-moc, \"true\", \"42\", \"a: b\"]",
            "aliases: [INFO-F-101, \"[RFC-1]\", \"null\"]",
        ] {
            assert!(fm.contains(expected), "manquant `{expected}` dans:\n{fm}");
        }
    }

    #[test]
    fn insert_under_exact_heading_ignores_prefix_frontmatter_and_fences() {
        // 1. Préfixe `## Liens utiles` avant `## Liens` : doit insérer sous `## Liens` uniquement.
        let doc = "# Note\n\n## Liens utiles\n- [[U]]\n\n## Liens\n- [[A]]\n\n## Suite\ntexte\n";
        let out = add_link(doc, "B", "B").unwrap();
        let utiles = out.find("## Liens utiles").unwrap();
        let liens = out.find("## Liens\n").unwrap();
        let link_b = out.find("- [[B|B]]").unwrap();
        let suite = out.find("## Suite").unwrap();
        assert!(utiles < liens && liens < link_b && link_b < suite, "{out}");

        // 2. `## Liens` uniquement dans le frontmatter et dans des blocs de code (``` et ~~~~) :
        //    doit créer une vraie section `## Liens` en fin de note.
        let tricky = "\
---
title: \"## Liens\"
desc: \"## Liens\"
---
# Note

```markdown
## Liens
- [[Fake1]]
```

~~~~
## Liens
```
## Liens
~~~~

## Liens utiles
- [[U]]
";
        let out2 = add_link(tricky, "Real", "Real").unwrap();
        let utiles2 = out2.find("## Liens utiles").unwrap();
        let real_section = out2.rfind("\n## Liens\n- [[Real|Real]]\n").unwrap();
        assert!(real_section > utiles2, "{out2}");
    }

    #[test]
    fn insert_under_preserves_code_blocks_with_fake_headings_in_section() {
        let doc = "\
# Note

## Liens
````markdown
## Fake
```
## StillFake
````
- [[A]]

## Next
fin
";
        let out = add_link(doc, "B", "B").unwrap();
        let close_fence = out.find("````\n- [[A]]").unwrap();
        let link_b = out.find("- [[B|B]]").unwrap();
        let next = out.find("## Next").unwrap();
        assert!(close_fence < link_b && link_b < next, "{out}");
        assert!(out.contains("````markdown\n## Fake\n```\n## StillFake\n````"), "{out}");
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

    #[test]
    fn multiline_yaml_and_inline_tags() {
        let md = "---\ntitle: \"Théorie des groupes\"\ntype: cours\ntags:\n  - maths\n  - \"algèbre\"\naliases:\n  - Groupes\n  - \"T.G.\"\n---\n# Titre\n\nVoir #algèbre/anneaux et #crypto, mais pas `#code` ni #fff ni :\n```\n#ignore-in-fence\n```\n";
        let meta = extract_meta("01-Cours/groupes.md", md);
        assert_eq!(meta.title, "Théorie des groupes");
        assert_eq!(meta.note_type.as_deref(), Some("cours"));
        assert_eq!(meta.tags, vec!["maths", "algèbre", "algèbre/anneaux", "crypto"]);
        assert_eq!(meta.aliases, vec!["Groupes", "T.G."]);
    }
}
