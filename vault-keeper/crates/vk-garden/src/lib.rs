//! Étape `Garden` et jardinage manuel (port de `kb/linker.py`, `lint.py`, `graph.py`).
//!
//! * [`lint`] : rapport qualité (frontmatter requis, liens cassés, notes orphelines).
//! * [`autolink_plan`] : `WritePlan` d'`AddLink` quand une note mentionne le
//!   titre d'une autre (jamais de réécriture du texte : on ajoute sous `## Liens`).
//! * [`graph_json`] : couleurs du graphe Obsidian à partir des dossiers du profil.
//!
//! Lecture seule sur le disque : toute écriture passe par `vk-vault`.

use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use unicode_normalization::UnicodeNormalization;
use vk_config::VaultCfg;
use vk_types::{VkResult, WriteOp, WritePlan};
use vk_vault::{render, Vault};

/// Champs requis par type (comme `note_types` de kb).
pub fn required_fields(note_type: &str) -> &'static [&'static str] {
    match note_type {
        "session" => &["title", "type", "tags", "created", "source"],
        _ => &["title", "type", "tags", "created"],
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LintReport {
    pub notes: usize,
    pub missing_fields: Vec<(String, Vec<String>)>,
    pub broken_links: Vec<(String, String)>,
    pub orphans: Vec<String>,
    pub outside_allowed: Vec<String>,
}

impl LintReport {
    pub fn issues(&self) -> usize {
        self.missing_fields.len() + self.broken_links.len() + self.orphans.len() + self.outside_allowed.len()
    }
}

fn wikilinks(text: &str) -> Vec<String> {
    let re = Regex::new(r"\[\[([^\]|#^]+)(?:[#^][^\]|]*)?(?:\|[^\]]*)?\]\]").expect("regex");
    re.captures_iter(text).map(|c| c[1].trim().to_string()).collect()
}

fn norm(s: &str) -> String {
    s.nfc().collect::<String>().to_lowercase()
}

/// Résout un lien Obsidian (chemin complet ou simple nom) vers une note existante.
fn resolve<'a>(link: &str, notes: &'a [String], by_name: &'a BTreeMap<String, Vec<String>>) -> Option<&'a String> {
    let l = norm(link.trim_end_matches(".md"));
    notes.iter().find(|n| norm(n) == l).or_else(|| by_name.get(&l).and_then(|v| v.first()))
}

pub fn lint(vault: &Vault) -> VkResult<LintReport> {
    let notes = vault.iter_notes();
    let mut by_name: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for n in &notes {
        by_name.entry(norm(n.rsplit('/').next().unwrap_or(n))).or_default().push(n.clone());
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
        let (fields, raw, _) = render::split_frontmatter(&text);
        if !raw.is_empty() {
            let ty = fields.iter().find(|(k, _)| k == "type").map(|(_, v)| v.as_str()).unwrap_or("note");
            let missing: Vec<String> =
                required_fields(ty).iter().filter(|f| !fields.iter().any(|(k, _)| k == *f)).map(|s| s.to_string()).collect();
            if !missing.is_empty() {
                r.missing_fields.push((n.clone(), missing));
            }
        }
        for l in wikilinks(&text) {
            match resolve(&l, &notes, &by_name) {
                Some(t) => {
                    linked.insert(t.clone());
                    has_out.insert(n.clone());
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
pub fn autolink_plan(vault: &Vault, only: Option<&[String]>, max_links: usize) -> VkResult<Option<WritePlan>> {
    let notes = vault.iter_notes();
    let titles: Vec<(String, String)> =
        notes.iter().map(|n| (n.clone(), n.rsplit('/').next().unwrap_or(n).to_string())).filter(|(_, t)| t.chars().count() >= 4).collect();
    let mut ops = vec![];
    let mut base = vec![];
    for n in &notes {
        if let Some(o) = only {
            if !o.contains(n) {
                continue;
            }
        }
        if !vault.folder_allowed(n) {
            continue;
        }
        let rel = format!("{n}.md");
        let text = vault.read(&rel)?.unwrap_or_default();
        if render::is_locked(&text) {
            continue;
        }
        let existing: BTreeSet<String> = wikilinks(&text).into_iter().map(|l| norm(&l)).collect();
        let (_, _, body) = render::split_frontmatter(&text);
        let body_n = norm(body);
        let mut added = 0;
        for (target, title) in &titles {
            if target == n || added >= max_links {
                continue;
            }
            if existing.contains(&norm(target)) || existing.contains(&norm(title)) {
                continue;
            }
            let pat = format!(r"(?u)(^|[^\w]){}([^\w]|$)", regex::escape(&norm(title)));
            if Regex::new(&pat).map(|re| re.is_match(&body_n)).unwrap_or(false) {
                ops.push(WriteOp::AddLink { from: n.clone(), to: target.clone(), label: title.clone() });
                added += 1;
            }
        }
        if added > 0 {
            base.push((rel.clone(), vault.fingerprint(&rel)?));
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
        rationale: "liens automatiques (mention de titre)".into(),
        provider_usage: vec![],
        base,
    }))
}

/// `.obsidian/graph.json` fusionné : on remplace `colorGroups`, on garde le reste.
pub fn graph_json(existing: Option<&str>, cfg: &VaultCfg) -> String {
    let mut v: serde_json::Value = existing.and_then(|e| serde_json::from_str(e).ok()).unwrap_or_else(|| serde_json::json!({}));
    let groups: Vec<serde_json::Value> = cfg
        .folders
        .iter()
        .filter_map(|(name, f)| {
            let c = f.color.as_deref()?.trim_start_matches('#');
            let rgb = u32::from_str_radix(c, 16).ok()?;
            Some(serde_json::json!({"query": format!("path:\"{name}\""), "color": {"a": 1, "rgb": rgb}}))
        })
        .collect();
    if let Some(o) = v.as_object_mut() {
        o.insert("colorGroups".into(), serde_json::Value::Array(groups));
    }
    serde_json::to_string_pretty(&v).unwrap_or_default()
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
}
