//! Classification déterministe d'un document (D2) : pure, sans IO ni LLM.
//! Le résultat peut ensuite être affiné par le LLM (`Classification::merge_llm`).

use regex::{Regex, RegexBuilder};
use std::sync::LazyLock;
use vk_types::classify::{ClassSource, Classification, DocKind, LengthClass};
use vk_types::Sensitivity;

/// Nombre de caractères examinés pour la langue.
const LANG_WINDOW: usize = 4000;
/// Nombre minimal de mots-outils pour conclure sur la langue.
const LANG_MIN_HITS: usize = 3;

const CODE_EXT: &[&str] = &[
    "rs", "py", "js", "jsx", "ts", "tsx", "go", "java", "c", "h", "cpp", "hpp", "cc", "cs", "sh", "bash", "zsh", "rb", "php", "kt",
    "swift", "lua", "sql", "scala", "r", "pl", "ps1",
];

fn re(p: &str) -> Regex {
    // Taille bornée : pas de regex géante.
    RegexBuilder::new(p).case_insensitive(true).multi_line(true).size_limit(1 << 20).build().expect("regex statique valide")
}

fn re_cs(p: &str) -> Regex {
    RegexBuilder::new(p).multi_line(true).size_limit(1 << 20).build().expect("regex statique valide")
}

static MATH: LazyLock<Regex> =
    LazyLock::new(|| re_cs(r"\$\$|\\frac|\\sum|\\int|\\begin\{equation\}|[∑∫√≤≥∀∃]|\$[^$\n]{1,80}[=^_\\][^$\n]{0,80}\$"));
static FENCE: LazyLock<Regex> = LazyLock::new(|| re_cs(r"^\s*```"));
static CODE_LINE: LazyLock<Regex> = LazyLock::new(|| {
    re_cs(r"^\s*(?:fn |def |class |import |from \S+ import |#include|function |const |let |pub |use \S+;|[{}]\s*$|.*;\s*$)")
});
static STOP_SECRET: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    vec![
        re(r"(?:mot de passe|password|passwd|mdp)\s*[:=]\s*\S{4,}"),
        re_cs(r"\b[A-Z]{2}\d{2}(?: ?[A-Z0-9]{4}){3,7}(?: ?[A-Z0-9]{1,4})?\b"),
        re_cs(r"-----BEGIN"),
        re_cs(r"\b[12] ?\d{2} ?(?:0[1-9]|1[0-2]) ?\d{2} ?\d{3} ?\d{3}(?: ?\d{2})?\b"),
        re_cs(r"\b(?:sk|ghp|xox[bp])[-_][A-Za-z0-9_-]{20,}"),
    ]
});
static KW_COURS: LazyLock<Regex> = LazyLock::new(|| re(r"\b(?:cours|chapitre|lecture|td|tp|exercices?|théorèmes?|theorem|lemme|lemma)\b"));
static KW_RECETTE: LazyLock<Regex> = LazyLock::new(|| re(r"\b(?:recette|ingrédients?|ingredients?)\b"));
static KW_ADMIN: LazyLock<Regex> = LazyLock::new(|| re(r"\b(?:facture|impôts?|impots?|contrat|attestation|iban)\b"));
static TS_LINE: LazyLock<Regex> = LazyLock::new(|| re_cs(r"^\s*\[?\d{1,2}:\d{2}(?::\d{2})?(?:[.,]\d{1,3})?\]?|-->"));
static SPEAKER: LazyLock<Regex> = LazyLock::new(|| re(r"^\s*(?:speaker|locuteur|intervenant)\s*\d*\s*:"));
static DATE: LazyLock<Regex> = LazyLock::new(|| re_cs(r"\b(?:\d{4}-\d{2}-\d{2}|\d{1,2}/\d{1,2}/\d{2,4})\b"));
static HEADING: LazyLock<Regex> = LazyLock::new(|| re_cs(r"^#{1,3} \S"));

const STOPWORDS: &[(&str, &[&str])] = &[
    ("fr", &["le", "les", "des", "et", "est", "une", "que", "dans", "pour", "pas", "qui", "sur", "avec", "nous", "vous"]),
    ("en", &["the", "and", "of", "to", "is", "that", "it", "for", "with", "are", "this", "was", "you", "not"]),
    ("es", &["el", "los", "las", "del", "y", "por", "para", "con", "se", "es", "su", "pero", "como", "más"]),
    ("de", &["der", "die", "das", "und", "ist", "nicht", "ein", "eine", "mit", "von", "zu", "auf", "für", "den"]),
    ("it", &["il", "gli", "di", "che", "per", "non", "sono", "della", "con", "una", "questo", "anche", "è", "più"]),
];

fn extension(file_name: &str) -> String {
    file_name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default()
}

fn detect_lang(text: &str) -> String {
    let head: String = text.chars().take(LANG_WINDOW).collect::<String>().to_lowercase();
    let mut best = ("und", 0usize);
    let mut second = 0usize;
    for (lang, words) in STOPWORDS {
        let hits = head.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty() && words.contains(w)).count();
        if hits > best.1 {
            second = best.1;
            best = (lang, hits);
        } else if hits > second {
            second = hits;
        }
    }
    if best.1 >= LANG_MIN_HITS && best.1 > second {
        best.0.to_string()
    } else {
        "und".to_string()
    }
}

fn heuristic_sensitivity(kind: DocKind, text: &str) -> Sensitivity {
    if STOP_SECRET.iter().any(|r| r.is_match(text)) {
        Sensitivity::Secret
    } else if kind == DocKind::Admin {
        Sensitivity::Private
    } else {
        Sensitivity::Public
    }
}

/// Classe un document sans aucun appel LLM. `floor` = sensibilité imposée par
/// le dossier / la règle / le watcher : le résultat ne descend jamais dessous.
pub fn heuristic(file_name: &str, text: &str, floor: Sensitivity) -> Classification {
    let chars = text.chars().count();
    let length = LengthClass::of(chars);
    let ext = extension(file_name);
    let code_ext = CODE_EXT.contains(&ext.as_str());
    let name = file_name.to_lowercase();

    let nonblank = text.lines().filter(|l| !l.trim().is_empty()).count();
    let code_lines = CODE_LINE.find_iter(text).count();
    let fenced = FENCE.find_iter(text).count() >= 2;
    let has_code = code_ext || fenced || code_lines >= 3;
    let has_math = MATH.is_match(text);
    let code_dominant = has_code && nonblank > 0 && code_lines * 5 >= nonblank * 2;

    let hits = |r: &Regex| r.find_iter(text).count();
    let name_hit = |r: &Regex| r.is_match(&name);
    let kind = if code_ext {
        DocKind::Code
    } else if matches!(ext.as_str(), "vtt" | "srt") || hits(&TS_LINE) >= 3 || hits(&SPEAKER) >= 3 {
        DocKind::Transcript
    } else if name_hit(&KW_RECETTE) || hits(&KW_RECETTE) >= 1 {
        DocKind::Recette
    } else if name_hit(&KW_ADMIN) || hits(&KW_ADMIN) >= 2 {
        DocKind::Admin
    } else if name_hit(&KW_COURS) || hits(&KW_COURS) >= 2 {
        DocKind::Cours
    } else if code_dominant {
        DocKind::Code
    } else if name.contains("journal") || name.contains("diary") || (length != LengthClass::Long && hits(&DATE) >= 2) {
        DocKind::Journal
    } else if length != LengthClass::Short && hits(&HEADING) >= 2 {
        DocKind::Article
    } else if text.trim().is_empty() {
        DocKind::Autre
    } else {
        DocKind::Notes
    };

    Classification {
        kind,
        lang: detect_lang(text),
        sensitivity: floor.max(heuristic_sensitivity(kind, text)),
        length,
        has_code,
        has_math,
        source: ClassSource::Heuristic,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const COURS_FR: &str = "# Chapitre 3 : les limites\n\nDans ce cours, nous allons voir que la limite d'une suite est unique. \
Le théorème suivant est important pour les exercices du TD. Il est utile de savoir que les suites bornées sont \
nombreuses et que nous pouvons les utiliser dans une démonstration.";
    const CODE_EN: &str = "use std::io;\n\nfn main() {\n    let x = 1;\n    println!(\"{}\", x);\n}\n";
    const LATEX: &str =
        "The energy is given by $$E = \\frac{1}{2} m v^2$$ and the sum \\sum_i x_i is the total of the values in this file.";
    const VTT: &str = "WEBVTT\n\n00:00:01.000 --> 00:00:03.000\nBonjour à tous\n\n00:00:03.500 --> 00:00:05.000\nMerci d'être là\n\n00:00:06.000 --> 00:00:08.000\nAllons-y\n";
    const FACTURE: &str = "Facture n°42 du 3 mars. Le contrat de maintenance est joint à cette attestation.";
    const SECRET: &str = "Notes perso. mot de passe: Tr0ub4dor&3 pour le wifi.";

    #[test]
    fn table() {
        struct C {
            name: &'static str,
            file: &'static str,
            text: &'static str,
            kind: DocKind,
            lang: &'static str,
            sens: Sensitivity,
            code: bool,
            math: bool,
        }
        let cases = [
            C {
                name: "cours fr",
                file: "analyse.md",
                text: COURS_FR,
                kind: DocKind::Cours,
                lang: "fr",
                sens: Sensitivity::Public,
                code: false,
                math: false,
            },
            C {
                name: "code en",
                file: "main.rs",
                text: CODE_EN,
                kind: DocKind::Code,
                lang: "und",
                sens: Sensitivity::Public,
                code: true,
                math: false,
            },
            C {
                name: "latex",
                file: "phys.md",
                text: LATEX,
                kind: DocKind::Notes,
                lang: "en",
                sens: Sensitivity::Public,
                code: false,
                math: true,
            },
            C {
                name: "vtt",
                file: "talk.vtt",
                text: VTT,
                kind: DocKind::Transcript,
                lang: "und",
                sens: Sensitivity::Public,
                code: false,
                math: false,
            },
            C {
                name: "facture",
                file: "scan.md",
                text: FACTURE,
                kind: DocKind::Admin,
                lang: "und",
                sens: Sensitivity::Private,
                code: false,
                math: false,
            },
            C {
                name: "secret",
                file: "n.md",
                text: SECRET,
                kind: DocKind::Notes,
                lang: "und",
                sens: Sensitivity::Secret,
                code: false,
                math: false,
            },
            C {
                name: "vide",
                file: "x.md",
                text: "",
                kind: DocKind::Autre,
                lang: "und",
                sens: Sensitivity::Public,
                code: false,
                math: false,
            },
        ];
        for c in cases {
            let r = heuristic(c.file, c.text, Sensitivity::Public);
            assert_eq!(r.kind, c.kind, "{} kind", c.name);
            assert_eq!(r.lang, c.lang, "{} lang", c.name);
            assert_eq!(r.sensitivity, c.sens, "{} sens", c.name);
            assert_eq!(r.has_code, c.code, "{} code", c.name);
            assert_eq!(r.has_math, c.math, "{} math", c.name);
            assert_eq!(r.source, ClassSource::Heuristic);
        }
    }

    #[test]
    fn floor_is_kept() {
        let r = heuristic("a.md", "bonjour", Sensitivity::Secret);
        assert_eq!(r.sensitivity, Sensitivity::Secret);
        assert_eq!(r.length, LengthClass::Short);
    }

    #[test]
    fn secret_indicators() {
        for t in [
            "RIB : FR76 3000 6000 0112 3456 7890 189",
            concat!("-----BEG", "IN OPENSSH PRIV", "ATE KEY-----"),
            "n° sécu 1 85 05 78 006 084 36",
            "password = hunter2hunter2",
        ] {
            assert_eq!(heuristic("a.md", t, Sensitivity::Public).sensitivity, Sensitivity::Secret, "{t}");
        }
        assert_eq!(heuristic("a.md", "le mot de passe est oublié", Sensitivity::Public).sensitivity, Sensitivity::Public);
    }

    #[test]
    fn lengths_and_fenced_code() {
        let long = "mot ".repeat(6000);
        assert_eq!(heuristic("a.md", &long, Sensitivity::Public).length, LengthClass::Long);
        let fenced = "Voici :\n```\nx\n```\n";
        assert!(heuristic("a.md", fenced, Sensitivity::Public).has_code);
    }

    #[test]
    fn misc_kinds() {
        assert_eq!(heuristic("r.md", "Ingrédients : farine, oeufs", Sensitivity::Public).kind, DocKind::Recette);
        let j = "2025-01-02 bonne journée\n2025-01-03 repos";
        assert_eq!(heuristic("a.md", j, Sensitivity::Public).kind, DocKind::Journal);
        let art = format!("# Titre\n\n{}\n\n## Suite\n\n{}", "texte ".repeat(400), "texte ".repeat(100));
        assert_eq!(heuristic("a.md", &art, Sensitivity::Public).kind, DocKind::Article);
        assert_eq!(heuristic("a.md", "Idée en vrac", Sensitivity::Public).kind, DocKind::Notes);
    }

    #[test]
    fn lang_detection() {
        assert_eq!(heuristic("a.md", "The cat and the dog are with you and it is that", Sensitivity::Public).lang, "en");
        assert_eq!(heuristic("a.md", "Der Hund ist nicht mit dem Mann und die Frau von der Stadt", Sensitivity::Public).lang, "de");
    }
}
