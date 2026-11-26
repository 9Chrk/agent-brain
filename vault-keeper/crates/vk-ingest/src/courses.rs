//! Synchro de cours (port de `hooks/watch_courses.py`) : helpers **purs**.
//!
//! * [`parse_course_folder`] : `F101 Programmation` → code court / complet / titre.
//! * [`prettify_extracted_text`] : texte brut de PDF → Markdown lisible.
//! * [`course_context`] : dossier relatif (`BA1/INFO/F101 Prog`) → année / thème / cours.
//!
//! Aucune IO : les chemins de notes sont construits par `vk-plan::courses`.

use regex::Regex;
use std::sync::OnceLock;
use unicode_normalization::UnicodeNormalization;

/// Caractères conservés par fiche (au-delà : avertissement + lien vers l'original).
pub const MAX_BODY: usize = 300_000;

fn re(cell: &'static OnceLock<Regex>, pat: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pat).expect("regex"))
}

/// Port de `slugify` (Python) : tout ce qui n'est pas `[a-zA-Z0-9À-ÿ_-]` devient `-`.
/// Conservé tel quel pour retrouver les fiches déjà générées par le script Python.
pub fn slugify_legacy(text: &str) -> String {
    static R: OnceLock<Regex> = OnceLock::new();
    let t = re(&R, r"[^a-zA-Z0-9\u{00C0}-\u{00FF}_-]+").replace_all(text.trim(), "-").into_owned();
    let t = t.trim_matches('-');
    if t.is_empty() {
        "note".into()
    } else {
        t.to_string()
    }
}

/// `(code court, code complet, titre)` d'un dossier de cours. Sans code : `("", "", dossier nettoyé)`.
pub fn parse_course_folder(theme: &str, folder: &str) -> (String, String, String) {
    static WS: OnceLock<Regex> = OnceLock::new();
    static CODE: OnceLock<Regex> = OnceLock::new();
    let cleaned = re(&WS, r"\s+").replace_all(folder.trim(), " ").into_owned();
    if let Some(m) = re(&CODE, r"^([A-Za-z]\d{3})\s+(.+)$").captures(&cleaned) {
        let short = m[1].to_uppercase();
        let full = format!("{}-{}", theme.to_uppercase(), short);
        return (short, full, m[2].trim().to_string());
    }
    (String::new(), String::new(), cleaned)
}

/// Forme NFC (les noms de fichiers macOS sont souvent NFD, les liens Obsidian NFC).
pub fn nfc(s: &str) -> String {
    s.nfc().collect()
}

/// URL `file://` d'un chemin absolu (port de `"file://" + urllib.parse.quote(path)` : seuls
/// les caractères non réservés et `/` restent tels quels). Chemins Windows : `C:\a b` → `file:///C:/a%20b`.
pub fn file_uri(path: &str) -> String {
    let p = path.replace('\\', "/");
    let p = if p.starts_with('/') { p } else { format!("/{p}") };
    let mut out = String::from("file://");
    for b in p.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'/' | b'_' | b'.' | b'-' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Retire l'en-tête YAML d'origine (sinon double frontmatter).
pub fn strip_frontmatter(text: &str) -> String {
    let t = text.replace("\r\n", "\n");
    if let Some(rest) = t.strip_prefix("---\n") {
        if let Some(end) = rest.find("\n---\n").map(|i| (i, 5)).or_else(|| rest.strip_suffix("\n---").map(|r| (r.len(), 4))) {
            return rest[(end.0 + end.1).min(rest.len())..].trim().to_string();
        }
    }
    t.trim().to_string()
}

/// Transforme le texte brut d'un PDF en Markdown lisible et structuré (port fidèle).
pub fn prettify_extracted_text(raw: &str) -> String {
    static HYPH: OnceLock<Regex> = OnceLock::new();
    static PAGENO: OnceLock<Regex> = OnceLock::new();
    static PAGESEP: OnceLock<Regex> = OnceLock::new();
    static DOTS: OnceLock<Regex> = OnceLock::new();
    static CHAP: OnceLock<Regex> = OnceLock::new();
    static SUB: OnceLock<Regex> = OnceLock::new();
    static BULLET: OnceLock<Regex> = OnceLock::new();
    static BLANKS: OnceLock<Regex> = OnceLock::new();

    let text = raw.replace("[Document subtitle]", "");
    // Recoller les césures : `(\w)-\n(\w)`.
    let text = re(&HYPH, r"(\w)-\n(\w)").replace_all(&text, "$1$2").into_owned();
    let mut out: Vec<String> = vec![];
    for line in text.lines() {
        let s = line.trim();
        if s.is_empty() {
            if out.last().is_some_and(|l| !l.is_empty()) {
                out.push(String::new());
            }
            continue;
        }
        if re(&PAGENO, r"(?i)^(Page\s+\d+(\s*(of|sur|/)\s*\d+)?|\d{1,3})$").is_match(s) {
            continue;
        }
        if let Some(m) = re(&PAGESEP, r"^---\s*Page\s+(\d+)\s*---$").captures(s) {
            if &m[1] != "1" {
                out.push(String::new());
                out.push(format!("---\n###### Page {}", &m[1]));
            }
            continue;
        }
        let s = re(&DOTS, r"\.{4,}\s*(\d+)$").replace(s, " *(p. $1)*").into_owned();
        if re(&CHAP, r"^([IVXLCDM]+\.|Chapitre\s+\d+|Partie\s+\d+)\s+\S+").is_match(&s) {
            out.push(String::new());
            out.push(format!("## {s}"));
            continue;
        }
        if re(&SUB, r"^\d+(\.\d+){0,2}[\.\)]\s+[A-Z\u{00C0}-\u{0178}]").is_match(&s) && s.chars().count() < 110 {
            out.push(String::new());
            out.push(format!("### {s}"));
            continue;
        }
        let bullet = re(&BULLET, "^[•▪▸►◦‣–—]\\s*");
        if bullet.is_match(&s) {
            out.push(bullet.replace(&s, "- ").into_owned());
            continue;
        }
        out.push(s);
    }
    let cleaned = out.join("\n");
    re(&BLANKS, r"\n{3,}").replace_all(&cleaned, "\n\n").trim().to_string()
}

/// Tronque à [`MAX_BODY`] caractères et ajoute l'avertissement (même message que le script).
pub fn truncate_body(body: &str) -> String {
    if body.chars().count() <= MAX_BODY {
        return body.to_string();
    }
    let cut: String = body.chars().take(MAX_BODY).collect();
    format!("{cut}\n\n> [!warning] Texte tronqué — ouvrir le fichier original pour la suite.")
}

/// Contexte d'un fichier de cours déduit de son dossier relatif à la racine du watcher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CourseContext {
    pub year: String,
    pub theme: String,
    /// Dossier du cours (3ᵉ niveau), `None` si le fichier est plus haut dans l'arbre.
    pub course_dir: Option<String>,
    pub short_code: String,
    pub full_code: String,
    pub title: String,
}

/// `BA1/INFO/F101 Prog/cours` → année `BA1`, thème `INFO`, cours `F101 Prog`.
/// Dossier vide : `Divers` / `General` (comme le script). Normalisé en NFC.
pub fn course_context(rel_dir: &str) -> CourseContext {
    let norm: String = rel_dir.nfc().collect();
    let parts: Vec<&str> = norm.split(['/', '\\']).filter(|p| !p.is_empty() && *p != ".").collect();
    let year = parts.first().map(|s| s.to_string()).unwrap_or_else(|| "Divers".into());
    let theme = parts.get(1).map(|s| s.to_string()).unwrap_or_else(|| "General".into());
    let course_dir = parts.get(2).map(|s| s.to_string());
    let (short_code, full_code, title) = match &course_dir {
        Some(c) => parse_course_folder(&theme, c),
        None => (String::new(), String::new(), "Général".into()),
    };
    CourseContext { year, theme, course_dir, short_code, full_code, title }
}

impl CourseContext {
    /// `INFO-F101 - Programmation`, ou le titre seul sans code.
    pub fn moc_name(&self) -> String {
        if self.full_code.is_empty() {
            self.title.clone()
        } else {
            format!("{} - {}", self.full_code, self.title)
        }
    }
    /// Chemin (sans `.md`) du MOC du cours, `None` hors dossier de cours.
    pub fn course_moc_rel(&self) -> Option<String> {
        let c = self.course_dir.as_ref()?;
        Some(format!("{}/{}/{}/{}", self.year, self.theme, c, slugify_legacy(&self.moc_name())))
    }
    pub fn theme_moc_rel(&self) -> String {
        format!("{0}/{1}/_INDEX-{0}-{1}", self.year, self.theme)
    }
    pub fn year_moc_rel(&self) -> String {
        format!("{0}/_INDEX-{0}", self.year)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_folder() {
        assert_eq!(parse_course_folder("info", "f101   Programmation  1"), ("F101".into(), "INFO-F101".into(), "Programmation 1".into()));
        assert_eq!(parse_course_folder("INFO", "INFO-F101 Prog"), (String::new(), String::new(), "INFO-F101 Prog".into()));
        assert_eq!(parse_course_folder("MATH", "Algèbre"), (String::new(), String::new(), "Algèbre".into()));
    }

    #[test]
    fn slug_legacy() {
        assert_eq!(slugify_legacy("INFO-F101 - Programmation"), "INFO-F101---Programmation");
        assert_eq!(slugify_legacy("Cours été (v2).md"), "Cours-été-v2-md");
        assert_eq!(slugify_legacy("???"), "note");
    }

    #[test]
    fn prettify_structure() {
        let raw = "[Document subtitle]\n--- Page 1 ---\nI. Introduction.......... 4\nChapitre 2 Les graphes\n1.1. Définitions\n• un point\nPage 3 of 57\n12\ncom-\nposé\n\n\n\n--- Page 2 ---\ntexte";
        let p = prettify_extracted_text(raw);
        assert!(p.contains("## I. Introduction *(p. 4)*"), "{p}");
        assert!(p.contains("## Chapitre 2 Les graphes"));
        assert!(p.contains("### 1.1. Définitions"));
        assert!(p.contains("- un point"));
        assert!(p.contains("composé"));
        assert!(p.contains("---\n###### Page 2"));
        assert!(!p.contains("Page 3 of 57") && !p.contains("\n12\n") && !p.contains("Page 1"));
        assert!(!p.contains("\n\n\n"));
    }

    #[test]
    fn frontmatter_and_truncate() {
        assert_eq!(strip_frontmatter("---\ntags: [a]\n---\n# Titre\n"), "# Titre");
        assert_eq!(strip_frontmatter("# Sans\n"), "# Sans");
        assert_eq!(truncate_body("court"), "court");
        let long = "x".repeat(MAX_BODY + 5);
        let t = truncate_body(&long);
        assert!(t.ends_with("pour la suite.") && t.starts_with("xxx") && t.contains("[!warning] Texte tronqué"));
    }

    #[test]
    fn uri_encoding() {
        assert_eq!(file_uri("/Users/a b/Cours é.pdf"), "file:///Users/a%20b/Cours%20%C3%A9.pdf");
        assert_eq!(file_uri("C:\\Cours\\a+b.pdf"), "file:///C%3A/Cours/a%2Bb.pdf");
    }

    #[test]
    fn context_levels() {
        let c = course_context("BA1/INFO/F101 Prog");
        assert_eq!((c.year.as_str(), c.theme.as_str(), c.title.as_str()), ("BA1", "INFO", "Prog"));
        assert_eq!(c.moc_name(), "INFO-F101 - Prog");
        assert_eq!(c.course_moc_rel().unwrap(), "BA1/INFO/F101 Prog/INFO-F101---Prog");
        assert_eq!(c.theme_moc_rel(), "BA1/INFO/_INDEX-BA1-INFO");
        assert_eq!(c.year_moc_rel(), "BA1/_INDEX-BA1");
        let t = course_context("BA1/INFO");
        assert!(t.course_dir.is_none() && t.course_moc_rel().is_none());
        let r = course_context("");
        assert_eq!((r.year.as_str(), r.theme.as_str()), ("Divers", "General"));
        // NFD (macOS) → NFC
        assert_eq!(course_context("BA1/INFO/Syste\u{0300}mes").course_dir.unwrap(), "Syst\u{e8}mes");
    }
}
