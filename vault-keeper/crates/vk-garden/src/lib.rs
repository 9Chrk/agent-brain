//! Étape `Garden` et jardinage manuel (port de `kb/linker.py`, `lint.py`, `graph.py`).
//!
//! * [`lint`] : rapport qualité (frontmatter requis, liens cassés, notes orphelines).
//! * [`autolink_plan`] : `WritePlan` d'`AddLink` quand une note mentionne le
//!   titre d'une autre (jamais de réécriture du texte : on ajoute sous `## Liens`).
//! * [`graph_json`] / [`graph_json_with`] : couleurs du graphe Obsidian (dossiers, groupes
//!   par coffre, groupes transverses, palette) — même ordre que `kb/graph.py`.
//! * Lint « sections dupliquées » : détection seule (port de `deduplicate_body` de
//!   `kb/cleaner.py`) ; la réécriture automatique a été abandonnée (jamais de réécriture).
//!
//! Lecture seule sur le disque : toute écriture passe par `vk-vault`.

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use unicode_normalization::UnicodeNormalization;
use vk_config::{GraphCfg, GraphGroup, Profile, VaultCfg};
use vk_types::{VkError, VkResult, WriteOp, WritePlan};
use vk_vault::{render, Vault};

/// Champs requis par type, valeurs intégrées (profil sans `note_types`).
pub fn required_fields(note_type: &str) -> Vec<String> {
    vk_config::default_required_fields(note_type)
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LintReport {
    pub notes: usize,
    pub missing_fields: Vec<(String, Vec<String>)>,
    pub broken_links: Vec<(String, String)>,
    pub orphans: Vec<String>,
    pub outside_allowed: Vec<String>,
    /// (note, titres de sections répétés) — rapport seul, rien n'est réécrit.
    #[serde(default)]
    pub duplicate_sections: Vec<(String, Vec<String>)>,
}

impl LintReport {
    pub fn issues(&self) -> usize {
        self.missing_fields.len()
            + self.broken_links.len()
            + self.orphans.len()
            + self.outside_allowed.len()
            + self.duplicate_sections.len()
    }
}

fn wikilinks(text: &str) -> Vec<String> {
    static RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\[\[([^\]|#^\r\n]+)(?:[#^][^\]|\r\n]*)?(?:\|[^\]\r\n]*)?\]\]").expect("regex"));
    re.captures_iter(text).map(|c| c[1].trim().to_string()).filter(|s| !s.is_empty()).collect()
}

/// Détecte l'ouverture ou la fermeture d'un bloc de code clôturé CommonMark
/// (0 à 3 espaces initiaux, ≥ 3 backticks ou tildes ; fermeture par le même
/// caractère de longueur ≥ ouverture suivi uniquement d'espaces/tabs).
fn update_fence(fence: &mut Option<(char, usize)>, line: &str) -> bool {
    let line = line.strip_suffix('\r').unwrap_or(line);
    let leading_spaces = line.bytes().take_while(|&b| b == b' ').count();
    if leading_spaces > 3 {
        return false;
    }
    let rest = &line[leading_spaces..];
    let Some(first) = rest.chars().next() else {
        return false;
    };
    if first != '`' && first != '~' {
        return false;
    }
    let run_len = rest.bytes().take_while(|&b| b == first as u8).count();
    if run_len < 3 {
        return false;
    }
    let after = &rest[run_len..];
    match *fence {
        None => {
            if first == '`' && after.contains('`') {
                return false;
            }
            *fence = Some((first, run_len));
            true
        }
        Some((ch, open_len)) => {
            if first == ch && run_len >= open_len && after.bytes().all(|b| b == b' ' || b == b'\t') {
                *fence = None;
                true
            } else {
                false
            }
        }
    }
}

/// Retire les segments de code inline CommonMark (simple ou multi-backticks).
fn strip_inline_code(line: &str) -> String {
    let bytes = line.as_bytes();
    let mut out = String::with_capacity(line.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'`' {
            let mut n = 0;
            while i + n < bytes.len() && bytes[i + n] == b'`' {
                n += 1;
            }
            let mut j = i + n;
            let mut closed = None;
            while j < bytes.len() {
                if bytes[j] == b'`' {
                    let mut m = 0;
                    while j + m < bytes.len() && bytes[j + m] == b'`' {
                        m += 1;
                    }
                    if m == n {
                        closed = Some(j + m);
                        break;
                    }
                    j += m;
                } else {
                    j += 1;
                }
            }
            if let Some(end) = closed {
                out.push(' ');
                i = end;
            } else {
                out.push_str(&line[i..i + n]);
                i += n;
            }
        } else {
            let start = i;
            while i < bytes.len() && bytes[i] != b'`' {
                i += 1;
            }
            out.push_str(&line[start..i]);
        }
    }
    out
}

/// Retire les blocs de code clôturés et le code inline d'un corps Markdown.
fn strip_code(body: &str) -> String {
    let mut out = String::with_capacity(body.len());
    let mut fence = None;
    for line in body.lines() {
        if update_fence(&mut fence, line) || fence.is_some() {
            continue;
        }
        out.push_str(&strip_inline_code(line));
        out.push('\n');
    }
    out
}

/// Extrait les wikilinks d'une note : frontmatter YAML (tel quel) + corps hors code.
fn note_wikilinks(text: &str) -> Vec<String> {
    let (_, raw, body) = render::split_frontmatter(text);
    let mut links = if raw.is_empty() { vec![] } else { wikilinks(raw) };
    links.extend(wikilinks(&strip_code(body)));
    links
}

/// Vrai si la ligne est un titre ATX CommonMark (`1..=6` `#` suivi d'espace/tab ou fin de ligne).
fn is_atx_heading(line: &str) -> bool {
    let line = line.strip_suffix('\r').unwrap_or(line);
    let leading = line.bytes().take_while(|&b| b == b' ').count();
    if leading > 3 {
        return false;
    }
    let rest = &line[leading..];
    let hashes = rest.bytes().take_while(|&b| b == b'#').count();
    if !(1..=6).contains(&hashes) {
        return false;
    }
    rest.as_bytes().get(hashes).is_none_or(|&b| b == b' ' || b == b'\t')
}

fn norm(s: &str) -> String {
    s.nfc().collect::<String>().to_lowercase()
}

/// Résout un lien Obsidian (chemin complet ou simple nom) vers une note existante.
/// `by_path` : chemin normalisé → note (première occurrence), calculé une fois par lint
/// (sinon O(liens × notes) normalisations : 23 s pour 5 000 notes au banc F4).
fn resolve<'a>(link: &str, by_path: &BTreeMap<String, &'a String>, by_name: &'a BTreeMap<String, Vec<String>>) -> Option<&'a String> {
    let l = norm(link.trim_end_matches(".md"));
    by_path.get(&l).copied().or_else(|| by_name.get(&l).and_then(|v| v.first()))
}

/// Section répétée dans une note : titre exact, lignes déjà présentes dans la
/// première occurrence (doublons stricts) et lignes nouvelles (à fusionner à la main).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DuplicateSection {
    pub heading: String,
    pub repeated_lines: usize,
    pub new_lines: usize,
}

/// Détecte les titres de section répétés (port **détection seule** de
/// `deduplicate_body` de `kb/cleaner.py`). Les `#` dans un bloc de code ne sont pas des titres.
pub fn duplicate_sections(body: &str) -> Vec<DuplicateSection> {
    let mut first: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut found: Vec<DuplicateSection> = vec![];
    let mut cur: Option<(String, bool)> = None; // (titre, est un doublon)
    let mut fence = None;
    for line in body.lines() {
        let is_fence_line = update_fence(&mut fence, line);
        if !is_fence_line && fence.is_none() && is_atx_heading(line) {
            let h = line.trim().to_string();
            if first.contains_key(&h) {
                if !found.iter().any(|d| d.heading == h) {
                    found.push(DuplicateSection { heading: h.clone(), repeated_lines: 0, new_lines: 0 });
                }
                cur = Some((h, true));
            } else {
                first.insert(h.clone(), BTreeSet::new());
                cur = Some((h, false));
            }
            continue;
        }
        let t = line.trim();
        if t.is_empty() {
            continue;
        }
        match &cur {
            Some((h, false)) => {
                first.entry(h.clone()).or_default().insert(t.to_string());
            }
            Some((h, true)) => {
                let seen = first.get(h).map(|s| s.contains(t)).unwrap_or(false);
                if let Some(d) = found.iter_mut().find(|d| &d.heading == h) {
                    if seen {
                        d.repeated_lines += 1;
                    } else {
                        d.new_lines += 1;
                    }
                }
            }
            None => {}
        }
    }
    found
}

/// Lint avec les valeurs intégrées (équivaut à un profil sans `note_types`).
pub fn lint(vault: &Vault) -> VkResult<LintReport> {
    lint_with(vault, &Profile::default())
}

/// Lint piloté par le profil (`note_types.<type>.required`).
pub fn lint_with(vault: &Vault, profile: &Profile) -> VkResult<LintReport> {
    let notes = vault.iter_notes();
    let mut by_name: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for n in &notes {
        by_name.entry(norm(n.rsplit('/').next().unwrap_or(n))).or_default().push(n.clone());
    }
    let mut by_path: BTreeMap<String, &String> = BTreeMap::new();
    for n in &notes {
        by_path.entry(norm(n)).or_insert(n);
    }
    let mut r = LintReport { notes: notes.len(), ..Default::default() };
    let mut linked: BTreeSet<String> = BTreeSet::new();
    let mut has_out: BTreeSet<String> = BTreeSet::new();
    for n in &notes {
        let text = vault.read(&format!("{n}.md"))?.unwrap_or_default();
        let top = n.split('/').next().unwrap_or("");
        let is_index = top.contains("Index") || top.starts_with('.');
        if !vault.folder_allowed(n) && !is_index && n.contains('/') && !top.eq_ignore_ascii_case(&vault.archive_dir) {
            r.outside_allowed.push(n.clone());
        }
        let (fields, raw, body) = render::split_frontmatter(&text);
        let dups = duplicate_sections(body);
        if !dups.is_empty() {
            r.duplicate_sections.push((n.clone(), dups.into_iter().map(|d| d.heading).collect()));
        }
        if !raw.is_empty() {
            let ty = fields.iter().find(|(k, _)| k == "type").map(|(_, v)| v.as_str()).unwrap_or("note");
            let missing: Vec<String> = profile
                .required_fields(ty)
                .into_iter()
                .filter(|f| !fields.iter().any(|(k, _)| k == f || (f == "created" && k == "synced_at")))
                .collect();
            if !missing.is_empty() {
                r.missing_fields.push((n.clone(), missing));
            }
        }
        let mut links = if raw.is_empty() { vec![] } else { wikilinks(raw) };
        links.extend(wikilinks(&strip_code(body)));
        for l in links {
            match resolve(&l, &by_path, &by_name) {
                Some(t) => {
                    if t != n {
                        linked.insert(t.clone());
                        has_out.insert(n.clone());
                    }
                }
                None if l.contains('.') && !l.ends_with(".md") => {} // pièce jointe (pdf, png…)
                None => r.broken_links.push((n.clone(), l)),
            }
        }
    }
    for n in &notes {
        if !linked.contains(n) && !has_out.contains(n) && !n.starts_with("00-") {
            r.orphans.push(n.clone());
        }
    }
    Ok(r)
}

/// Propose des liens : si le texte d'une note mentionne (mot entier, ≥ 4
/// caractères) le titre d'une autre note sans la lier, ajout d'un lien.
/// Vrai si `needle` apparaît dans `hay` comme mot entier (bornes = début/fin ou caractère
/// non alphanumérique ni `_`, comme `\\w` Unicode). Remplace une regex compilée par titre et
/// par note (O(notes²) compilations : 30 s pour 200 dépôts au banc F4).
fn mentions(hay: &str, needle: &str) -> bool {
    if needle.is_empty() {
        return false;
    }
    let word = |c: char| c.is_alphanumeric() || c == '_';
    // Boucle explicite : `match_indices` saute les occurrences qui se chevauchent
    // (`a-a` dans `xa-a-a`) ; après un candidat refusé on avance d'un seul caractère.
    let mut start = 0;
    while let Some(off) = hay[start..].find(needle) {
        let i = start + off;
        let before = hay[..i].chars().next_back().is_none_or(|c| !word(c));
        let after = hay[i + needle.len()..].chars().next().is_none_or(|c| !word(c));
        if before && after {
            return true;
        }
        start = i + hay[i..].chars().next().map_or(1, char::len_utf8);
    }
    false
}

/// Mots génériques trop fréquents pour devenir des cibles d'auto-lien fiables.
const AUTOLINK_STOPWORDS: &[&str] = &[
    "note",
    "notes",
    "index",
    "plan",
    "test",
    "tests",
    "cours",
    "todo",
    "readme",
    "inbox",
    "journal",
    "archives",
    "archive",
    "draft",
    "brouillon",
    "memo",
    "summary",
    "resume",
    "résumé",
    "liens",
    "links",
    "home",
    "accueil",
    "main",
    "general",
    "général",
    "info",
    "data",
    "file",
    "files",
    "document",
    "documents",
    "page",
    "pages",
    "list",
    "liste",
    "project",
    "projet",
    "projets",
    "tasks",
    "taches",
    "tâches",
];

/// Retire les blocs de code clôturés, le code inline, les liens existants et les URLs avant détection de mentions.
fn strip_code_and_urls(body: &str) -> String {
    static WIKILINK_RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    static MD_DEST_RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    static URL_RE: std::sync::OnceLock<Regex> = std::sync::OnceLock::new();
    let wl_re = WIKILINK_RE.get_or_init(|| Regex::new(r"\[\[[^\]\r\n]*\]\]").expect("regex"));
    let md_dest_re = MD_DEST_RE.get_or_init(|| Regex::new(r"\]\([^)\r\n]*\)").expect("regex"));
    let url_re = URL_RE.get_or_init(|| Regex::new(r"https?://\S+").expect("regex"));
    let mut out = String::with_capacity(body.len());
    let mut fence = None;
    for line in body.lines() {
        if update_fence(&mut fence, line) || fence.is_some() {
            continue;
        }
        let clean = strip_inline_code(line);
        let no_wl = wl_re.replace_all(&clean, " ");
        let no_md = md_dest_re.replace_all(&no_wl, "] ");
        out.push_str(&url_re.replace_all(&no_md, " "));
        out.push('\n');
    }
    out
}

fn is_valid_term(term: &str) -> bool {
    let n = norm(term);
    n.chars().count() >= 4 && !AUTOLINK_STOPWORDS.contains(&n.as_str())
}

pub fn autolink_plan(vault: &Vault, only: Option<&[String]>, max_links: usize) -> VkResult<Option<WritePlan>> {
    autolink_plan_with(vault, None, only, max_links, false)
}

/// Plan d'auto-liens durci :
/// - respecte la barrière de sensibilité (`vcfg`) : jamais de lien vers une note plus sensible (`Secret`) ;
/// - ignore les blocs de code, le code inline et les URLs ;
/// - ignore les titres trop génériques (stopwords FR/EN) ;
/// - reconnaît le nom de fichier, le `title` YAML et les `aliases` ;
/// - si `bidirectional` est actif, propose aussi le lien retour sous `## Liens` sur la note cible.
pub fn autolink_plan_with(
    vault: &Vault,
    vcfg: Option<&VaultCfg>,
    only: Option<&[String]>,
    max_links: usize,
    bidirectional: bool,
) -> VkResult<Option<WritePlan>> {
    let notes = vault.iter_notes();
    // Pré-calcule pour chaque note : (chemin, label, termes normalisés, verrouillée, texte).
    let mut index: Vec<(String, String, Vec<String>)> = Vec::with_capacity(notes.len());
    let mut meta_by_note: BTreeMap<String, (String, bool, BTreeSet<String>)> = BTreeMap::new();
    for n in &notes {
        let rel = format!("{n}.md");
        let text = vault.read(&rel)?.unwrap_or_default();
        let locked = render::is_locked(&text);
        let existing: BTreeSet<String> = note_wikilinks(&text).into_iter().map(|l| norm(&l).trim_end_matches(".md").to_string()).collect();
        let meta = render::extract_meta(n, &text);
        let stem = n.rsplit('/').next().unwrap_or(n).to_string();
        let mut terms: Vec<String> = vec![];
        for cand in std::iter::once(stem.clone()).chain(std::iter::once(meta.title.clone())).chain(meta.aliases) {
            let trimmed = cand.trim();
            if is_valid_term(trimmed) {
                let nc = norm(trimmed);
                if !terms.contains(&nc) {
                    terms.push(nc);
                }
            }
        }
        let label = stem;
        meta_by_note.insert(n.clone(), (label.clone(), locked, existing));
        if !terms.is_empty() {
            index.push((n.clone(), label, terms));
        }
    }

    let mut ops = vec![];
    let mut base_seen = BTreeSet::new();
    let mut base = vec![];
    let mut planned_edges: BTreeSet<(String, String)> = BTreeSet::new();
    let mut added_per_note: BTreeMap<String, usize> = BTreeMap::new();

    for n in &notes {
        if let Some(o) = only {
            if !o.contains(n) {
                continue;
            }
        }
        if !vault.folder_allowed(n) {
            continue;
        }
        let Some((src_label, src_locked, existing)) = meta_by_note.get(n) else {
            continue;
        };
        if *src_locked {
            continue;
        }
        let rel = format!("{n}.md");
        let text = vault.read(&rel)?.unwrap_or_default();
        let (_, _, body) = render::split_frontmatter(&text);
        let body_n = norm(&strip_code_and_urls(body));
        let src_sens = vcfg.map(|c| c.sensitivity_of(n));

        for (target, label, terms) in &index {
            let src_added = added_per_note.get(n).copied().unwrap_or(0);
            if target == n || src_added >= max_links {
                continue;
            }
            // Barrière de confidentialité : une note publique/privée ne reçoit jamais de lien vers un dossier `Secret`.
            if let (Some(c), Some(ss)) = (vcfg, src_sens) {
                let ts = c.sensitivity_of(target);
                if ts > ss {
                    continue;
                }
            }
            if existing.contains(&norm(target))
                || existing.contains(&norm(target.rsplit('/').next().unwrap_or(target)))
                || existing.contains(&norm(label))
                || planned_edges.contains(&(n.clone(), target.clone()))
            {
                continue;
            }
            if terms.iter().any(|t| mentions(&body_n, t)) {
                planned_edges.insert((n.clone(), target.clone()));
                ops.push(WriteOp::AddLink { from: n.clone(), to: target.clone(), label: label.clone() });
                *added_per_note.entry(n.clone()).or_insert(0) += 1;
                if base_seen.insert(rel.clone()) {
                    base.push((rel.clone(), vault.fingerprint(&rel)?));
                }

                if bidirectional && vault.folder_allowed(target) {
                    let ok_sens = match (vcfg, src_sens) {
                        (Some(c), Some(ss)) => ss <= c.sensitivity_of(target),
                        _ => true,
                    };
                    if ok_sens {
                        if let Some((_, t_locked, t_existing)) = meta_by_note.get(target) {
                            let count = added_per_note.get(target).copied().unwrap_or(0);
                            if !*t_locked
                                && count < max_links
                                && !t_existing.contains(&norm(n))
                                && !t_existing.contains(&norm(src_label))
                                && planned_edges.insert((target.clone(), n.clone()))
                            {
                                ops.push(WriteOp::AddLink { from: target.clone(), to: n.clone(), label: src_label.clone() });
                                *added_per_note.entry(target.clone()).or_insert(0) += 1;
                                let trel = format!("{target}.md");
                                if base_seen.insert(trel.clone()) {
                                    base.push((trel.clone(), vault.fingerprint(&trel)?));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    if ops.is_empty() {
        return Ok(None);
    }
    Ok(Some(WritePlan {
        job_id: format!("garden-{}", vk_types::today()),
        vault: vault.id.clone(),
        ops,
        confidence: 1.0,
        rationale: "liens automatiques (mention de titre ou alias)".into(),
        provider_usage: vec![],
        base,
    }))
}

fn color_group(query: &str, color: &str) -> Option<serde_json::Value> {
    let rgb = u32::from_str_radix(color.trim_start_matches('#'), 16).ok()?;
    Some(serde_json::json!({"query": query, "color": {"a": 1, "rgb": rgb}}))
}

fn group_json(g: &GraphGroup) -> Option<serde_json::Value> {
    color_group(&g.query, &g.color)
}

/// Couleur de palette stable pour un nom de dossier (hachage SHA-256 du nom).
fn palette_color<'a>(palette: &'a [String], name: &str) -> Option<&'a String> {
    if palette.is_empty() {
        return None;
    }
    let h = vk_vault::sha256_hex(name.as_bytes());
    let n = u64::from_str_radix(&h[..15], 16).unwrap_or(0);
    palette.get((n % palette.len() as u64) as usize)
}

/// `.obsidian/graph.json` fusionné (sans groupes transverses ni palette).
pub fn graph_json(existing: Option<&str>, cfg: &VaultCfg) -> String {
    graph_json_with(existing, cfg, &GraphCfg::default(), None)
}

/// Comme `kb/graph.py::build_groups`, dans le même ordre : groupes transverses
/// (`graph.extra_groups`) en tête — le premier qui correspond gagne — puis, soit les
/// `graph_groups` du coffre (s'il y en a), soit un groupe par dossier déclaré ; les dossiers
/// sans couleur et (si `root` est fourni) les dossiers présents sur disque mais non déclarés
/// reçoivent une couleur de `graph.palette`. On remplace `colorGroups`, on garde le reste.
///
/// Refuse un `existing` non vide qui n'est pas un objet JSON valide plutôt que de l'écraser
/// silencieusement par `{}`.
pub fn try_graph_json_with(existing: Option<&str>, cfg: &VaultCfg, graph: &GraphCfg, root: Option<&Path>) -> VkResult<String> {
    let mut v: serde_json::Value = match existing {
        Some(s) if !s.trim().is_empty() => {
            let parsed: serde_json::Value =
                serde_json::from_str(s).map_err(|e| VkError::InvalidOutput(format!("graph.json invalide : {e}")))?;
            if !parsed.is_object() {
                return Err(VkError::InvalidOutput("graph.json invalide : un objet JSON racine est attendu".into()));
            }
            parsed
        }
        _ => serde_json::json!({}),
    };
    let mut groups: Vec<serde_json::Value> = graph.extra_groups.iter().filter_map(group_json).collect();
    if !cfg.graph_groups.is_empty() {
        groups.extend(cfg.graph_groups.iter().filter_map(group_json));
    } else {
        for (name, f) in &cfg.folders {
            let color = f.color.as_deref().or_else(|| palette_color(&graph.palette, name).map(String::as_str));
            if let Some(g) = color.and_then(|c| color_group(&format!("path:\"{name}\""), c)) {
                groups.push(g);
            }
        }
        if let Some(root) = root {
            let mut dirs: Vec<String> = std::fs::read_dir(root)
                .map(|rd| {
                    rd.flatten()
                        .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
                        .filter_map(|e| e.file_name().into_string().ok())
                        .collect()
                })
                .unwrap_or_default();
            dirs.sort();
            for d in dirs.iter().filter(|d| !d.starts_with('.') && !cfg.folders.contains_key(*d)) {
                if let Some(g) = palette_color(&graph.palette, d).and_then(|c| color_group(&format!("path:\"{d}\""), c)) {
                    groups.push(g);
                }
            }
        }
    }
    if let Some(o) = v.as_object_mut() {
        o.insert("colorGroups".into(), serde_json::Value::Array(groups));
    }
    serde_json::to_string_pretty(&v).map_err(|e| VkError::InvalidOutput(format!("sérialisation graph.json : {e}")))
}

/// Variante historique tolérante (retombe sur `{}` si `existing` est corrompu).
/// Préférer [`try_graph_json_with`] pour préserver un `graph.json` malformé.
pub fn graph_json_with(existing: Option<&str>, cfg: &VaultCfg, graph: &GraphCfg, root: Option<&Path>) -> String {
    try_graph_json_with(existing, cfg, graph, root).unwrap_or_else(|_| try_graph_json_with(None, cfg, graph, root).unwrap_or_default())
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod tests {
    use super::*;

    fn vault() -> (tempfile::TempDir, Vault) {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("v");
        for f in ["01-Cours", "Divers"] {
            std::fs::create_dir_all(root.join(f)).unwrap();
        }
        std::fs::write(
            root.join("01-Cours/Groupes.md"),
            "---\ntitle: G\ntype: fiche\ntags: [x]\ncreated: 2026-01-01\n---\n# G\nVoir [[Anneaux]] et [[Inexistante]] et [[scan.pdf]].\n",
        )
        .unwrap();
        std::fs::write(root.join("01-Cours/Anneaux.md"), "---\ntitle: A\ntype: fiche\n---\n# A\nLes anneaux généralisent les groupes.\n")
            .unwrap();
        std::fs::write(root.join("01-Cours/Seule.md"), "# seule\n").unwrap();
        std::fs::write(root.join("Divers/x.md"), "# x\n").unwrap();
        let v = Vault::open("main", &root, vec!["01-Cours".into()], "00-Inbox", "99-Archives", &d.path().join("l")).unwrap();
        (d, v)
    }

    #[test]
    fn lint_finds_issues() {
        let (_d, v) = vault();
        let r = lint(&v).unwrap();
        assert_eq!(r.notes, 4);
        assert_eq!(r.broken_links, vec![("01-Cours/Groupes".to_string(), "Inexistante".to_string())]);
        assert!(r.missing_fields.iter().any(|(n, m)| n == "01-Cours/Anneaux" && m.contains(&"tags".to_string())));
        assert!(r.orphans.contains(&"01-Cours/Seule".to_string()));
        assert_eq!(r.outside_allowed, vec!["Divers/x".to_string()]);
    }

    #[test]
    fn autolink_adds_missing_links_only() {
        let (_d, v) = vault();
        let p = autolink_plan(&v, None, 5).unwrap().unwrap();
        // « Anneaux » mentionne « groupes » sans lien → lien ajouté ; Groupes→Anneaux existe déjà.
        assert_eq!(
            p.ops,
            vec![WriteOp::AddLink { from: "01-Cours/Anneaux".into(), to: "01-Cours/Groupes".into(), label: "Groupes".into() }]
        );
        v.apply(&p, "2026-01-01").unwrap();
        assert!(autolink_plan(&v, None, 5).unwrap().is_none(), "idempotent");
    }

    #[test]
    fn graph_colors_merge() {
        let cfg: VaultCfg = toml::from_str("id='m'\npath='/x'\n[folders.'01-Cours']\ncolor='#38bdf8'\n").unwrap();
        let j = graph_json(Some(r#"{"showTags":true,"colorGroups":[]}"#), &cfg);
        let v: serde_json::Value = serde_json::from_str(&j).unwrap();
        assert_eq!(v["showTags"], true);
        assert_eq!(v["colorGroups"][0]["color"]["rgb"], 0x38bdf8);
        assert_eq!(v["colorGroups"][0]["query"], "path:\"01-Cours\"");
    }

    #[test]
    fn lint_is_profile_driven() {
        let (_d, v) = vault();
        let mut p = Profile::default();
        p.note_types.insert("fiche".into(), vk_config::NoteTypeCfg { required: vec!["title".into(), "summary".into()] });
        let r = lint_with(&v, &p).unwrap();
        let m = r.missing_fields.iter().find(|(n, _)| n == "01-Cours/Anneaux").unwrap();
        assert_eq!(m.1, vec!["summary".to_string()]);
    }

    #[test]
    fn mentions_whole_words_only() {
        assert!(mentions("voir la note graphe ici", "graphe"));
        assert!(mentions("graphe", "graphe"));
        assert!(mentions("(graphe).", "graphe"));
        assert!(!mentions("paragraphe", "graphe"));
        assert!(!mentions("graphes", "graphe"));
        assert!(!mentions("graphe_x", "graphe"));
        assert!(mentions("éléphant rose", "éléphant"));
        assert!(!mentions("xéléphant", "éléphant"));
        assert!(mentions("a graphes graphe", "graphe"), "occurrence suivante");
        assert!(!mentions("abc", ""));
        assert!(mentions("xa-a-a", "a-a"), "occurrences qui se chevauchent");
        assert!(mentions("éa-a-a", "a-a"));
        assert!(!mentions("xa-a-ax", "a-a"));
    }

    #[test]
    fn detects_duplicate_sections_report_only() {
        let body = "# T\n### Décisions\n- a\n- b\n### Autre\nx\n### Décisions\n- a\n- c\n```sh\n# commentaire\n```\n";
        let d = duplicate_sections(body);
        assert_eq!(d, vec![DuplicateSection { heading: "### Décisions".into(), repeated_lines: 1, new_lines: 4 }]);
        assert!(duplicate_sections("# A\n## B\n## C\n").is_empty());
    }

    #[test]
    fn lint_reports_duplicate_sections() {
        let (d, v) = vault();
        std::fs::write(
            d.path().join("v/01-Cours/Dup.md"),
            "---\ntitle: D\ntype: fiche\ntags: [x]\ncreated: 2026-01-01\n---\n## S\n- a\n## S\n- a\n",
        )
        .unwrap();
        let r = lint(&v).unwrap();
        assert_eq!(r.duplicate_sections, vec![("01-Cours/Dup".to_string(), vec!["## S".to_string()])]);
    }

    #[test]
    fn lint_accepts_legacy_synced_at_for_created() {
        let (d, v) = vault();
        std::fs::write(
            d.path().join("v/01-Cours/LegacyCours.md"),
            "---\ntitle: Cours ULB\ntype: fiche\ntags: [ulb]\nsynced_at: 2026-03-01\n---\n# Cours ULB\n",
        )
        .unwrap();
        let r = lint(&v).unwrap();
        assert!(!r.missing_fields.iter().any(|(n, _)| n == "01-Cours/LegacyCours"), "{:?}", r.missing_fields);
    }

    #[test]
    fn graph_order_extra_then_vault_groups_or_folders_then_palette() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("Libre")).unwrap();
        let cfg: VaultCfg = toml::from_str("id='m'\npath='/x'\n[folders.'A']\ncolor='#111111'\n[folders.'B']\n").unwrap();
        let graph = GraphCfg {
            extra_groups: vec![GraphGroup { query: "tag:#auto".into(), color: "#fde047".into() }],
            palette: vec!["#22d3ee".into(), "#e879f9".into()],
        };
        let j: serde_json::Value = serde_json::from_str(&graph_json_with(None, &cfg, &graph, Some(d.path()))).unwrap();
        let q: Vec<&str> = j["colorGroups"].as_array().unwrap().iter().map(|g| g["query"].as_str().unwrap()).collect();
        assert_eq!(q, vec!["tag:#auto", "path:\"A\"", "path:\"B\"", "path:\"Libre\""]);
        let cfg2: VaultCfg = toml::from_str("id='m'\npath='/x'\n[[graph_groups]]\nquery='path:INFO'\ncolor='#38bdf8'\n").unwrap();
        let j: serde_json::Value = serde_json::from_str(&graph_json_with(None, &cfg2, &graph, Some(d.path()))).unwrap();
        let q: Vec<&str> = j["colorGroups"].as_array().unwrap().iter().map(|g| g["query"].as_str().unwrap()).collect();
        assert_eq!(q, vec!["tag:#auto", "path:INFO"]);
    }

    #[test]
    fn try_graph_json_with_rejects_malformed_and_non_object() {
        let cfg: VaultCfg = toml::from_str("id='m'\npath='/x'\n[folders.'01-Cours']\ncolor='#38bdf8'\n").unwrap();
        let graph = GraphCfg::default();

        for bad in ["{not valid json", "[]", "[1, 2]", "\"hello\"", "42", "null", "true"] {
            let err = try_graph_json_with(Some(bad), &cfg, &graph, None).unwrap_err();
            assert!(matches!(err, VkError::InvalidOutput(_)), "attendu InvalidOutput pour {bad}, obtenu {err:?}");
        }
    }

    #[test]
    fn try_graph_json_with_accepts_none_empty_and_valid_object() {
        let cfg: VaultCfg = toml::from_str("id='m'\npath='/x'\n[folders.'01-Cours']\ncolor='#38bdf8'\n").unwrap();
        let graph = GraphCfg::default();

        for empty in [None, Some(""), Some("   \n\t ")] {
            let out = try_graph_json_with(empty, &cfg, &graph, None).unwrap();
            let v: serde_json::Value = serde_json::from_str(&out).unwrap();
            assert_eq!(v["colorGroups"][0]["query"], "path:\"01-Cours\"");
            assert_eq!(v["colorGroups"][0]["color"]["rgb"], 0x38bdf8);
        }

        let existing = r#"{"showTags":true,"scale":1.5,"colorGroups":[]}"#;
        let out = try_graph_json_with(Some(existing), &cfg, &graph, None).unwrap();
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["showTags"], true);
        assert_eq!(v["scale"], 1.5);
        assert_eq!(v["colorGroups"][0]["query"], "path:\"01-Cours\"");
    }
}
