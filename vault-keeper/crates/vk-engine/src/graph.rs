//! Graphe réel des coffres pour le Cortex (Option A : zéro métrique inventée).
//!
//! Lecture seule sur les coffres (`Vault::iter_notes` + `Vault::read`) : extrait les vrais
//! dossiers, notes Markdown, titres, tags, wikilinks réels, nombre de mots, dates de modification
//! réelles et extraits (masqués si la note est dans un dossier `Sensitivity::Secret`).

use crate::Engine;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::OnceLock;
use std::time::UNIX_EPOCH;
use vk_types::{Sensitivity, VkResult};
use vk_vault::render::{extract_meta, split_frontmatter};

const SKIP_PREFIXES: &[&str] = &["00-Index/QUALITE", "00-Index/AUTO-INDEX"];

fn sample_notes(notes: Vec<String>, limit: usize) -> Vec<String> {
    if notes.len() <= limit {
        return notes;
    }
    let mut folders = BTreeMap::<String, VecDeque<String>>::new();
    for note in notes {
        let folder = note.split_once('/').map_or("", |(folder, _)| folder);
        folders.entry(folder.to_owned()).or_default().push_back(note);
    }
    let mut pending: VecDeque<_> = folders.into_values().collect();
    let mut sample = Vec::with_capacity(limit);
    while sample.len() < limit {
        let Some(mut folder) = pending.pop_front() else { break };
        if let Some(note) = folder.pop_front() {
            sample.push(note);
        }
        if !folder.is_empty() {
            pending.push_back(folder);
        }
    }
    sample
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CortexVaultInfo {
    pub id: String,
    pub name: String,
    pub path: String,
    pub note_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CortexNoteNode {
    /// Identifiant unique `vault::path` (sans `.md`).
    pub id: String,
    pub vault: String,
    /// Chemin relatif au coffre (sans `.md`).
    pub path: String,
    /// Dossier racine (ou `"Racine"`).
    pub folder: String,
    pub title: String,
    pub tags: Vec<String>,
    pub excerpt: String,
    /// Date de dernière modification sur disque (ISO UTC, si disponible).
    pub updated_at: Option<String>,
    pub words: usize,
    pub in_links: usize,
    pub out_links: usize,
    /// `true` pour les MOC, index et notes fortement connectées (pôles corticaux).
    pub is_hub: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CortexNoteEdge {
    pub from: String,
    pub to: String,
    /// `"wikilink"` ou `"folder"`.
    pub kind: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
pub struct CortexGraphData {
    pub vaults: Vec<CortexVaultInfo>,
    pub nodes: Vec<CortexNoteNode>,
    pub edges: Vec<CortexNoteEdge>,
    pub total_notes: usize,
    #[serde(default)]
    pub truncated: bool,
    #[serde(default)]
    pub ambiguous_links: usize,
    #[serde(default)]
    pub unresolved_links: usize,
}

fn wikilinks(body: &str) -> Vec<String> {
    static RE: OnceLock<Regex> = OnceLock::new();
    let re = RE.get_or_init(|| Regex::new(r"\[\[([^\]|#^]+)(?:[#^][^\]|]*)?(?:\|[^\]]*)?\]\]").expect("regex"));
    re.captures_iter(body).map(|c| c[1].trim().trim_end_matches(".md").to_string()).filter(|s| !s.is_empty()).collect()
}

fn first_excerpt(body: &str) -> String {
    let mut lines = vec![];
    let mut in_fence = false;
    for raw in body.lines() {
        let t = raw.trim();
        if t.starts_with("```") || t.starts_with("~~~") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence || t.is_empty() || t.starts_with('#') || t.starts_with("---") || t.starts_with("![[") {
            continue;
        }
        let cleaned = t
            .trim_start_matches('>')
            .trim_start_matches('-')
            .trim_start_matches('*')
            .trim()
            .replace("**", "")
            .replace("__", "")
            .replace('`', "");
        if cleaned.len() >= 8 {
            lines.push(cleaned);
            if lines.join(" ").chars().count() >= 200 {
                break;
            }
        }
    }
    let joined = lines.join(" ");
    let clipped: String = joined.chars().take(220).collect();
    if joined.chars().count() > 220 {
        format!("{}…", clipped.trim_end())
    } else {
        clipped
    }
}

fn unix_to_iso_utc(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (h, m, s) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    // Algorithme civil de Howard Hinnant (jours depuis 1970-01-01 → AAAA-MM-JJ).
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let mo = if mp < 10 { mp + 3 } else { mp - 9 };
    let yr = if mo <= 2 { y + 1 } else { y };
    format!("{yr:04}-{mo:02}-{d:02}T{h:02}:{m:02}:{s:02}Z")
}

fn mtime_iso(path: &std::path::Path) -> Option<String> {
    let m = std::fs::metadata(path).ok()?.modified().ok()?;
    let secs = m.duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
    Some(unix_to_iso_utc(secs))
}

impl Engine {
    /// Construit le graphe réel des coffres (Option A) : coffres → hémisphères, dossiers/MOC → pôles,
    /// notes réelles → neurones reliés par leurs vrais `[[wikilinks]]`. Lecture seule, borné à `max_nodes`.
    pub fn cortex_graph(&self, max_nodes: usize) -> VkResult<CortexGraphData> {
        let cap = max_nodes.clamp(24, 600);
        let profile = self.profile();
        let mut vaults_info = Vec::new();
        let mut raw_nodes: Vec<(CortexNoteNode, Vec<String>)> = Vec::new();
        let mut total_notes = 0usize;
        let read_budget = (cap * 2).max(400);
        let per_vault_scan = read_budget.div_ceil(profile.vaults.len().max(1));
        let scan_limit = per_vault_scan.saturating_mul(2).max(1);
        let mut truncated = false;

        for vcfg in &profile.vaults {
            let root = vcfg.root();
            let vname = root.file_name().and_then(|n| n.to_str()).unwrap_or(&vcfg.id).to_string();
            if !root.is_dir() {
                vaults_info.push(CortexVaultInfo { id: vcfg.id.clone(), name: vname, path: vcfg.path.clone(), note_count: 0 });
                continue;
            }
            let Ok(v) = self.open_vault(&vcfg.id) else {
                continue;
            };
            let (raw_list, vault_truncated) = v.iter_notes_bounded(scan_limit);
            if vault_truncated {
                truncated = true;
            }
            let notes: Vec<String> = raw_list.into_iter().filter(|rel| !SKIP_PREFIXES.iter().any(|p| rel.starts_with(p))).collect();
            let count = notes.len();
            if count > per_vault_scan {
                truncated = true;
            }
            total_notes += count;
            vaults_info.push(CortexVaultInfo { id: vcfg.id.clone(), name: vname, path: vcfg.path.clone(), note_count: count });

            // Distribuer les lectures entre coffres et dossiers pour inclure
            // les petits dossiers même après un gros préfixe alphabétique.
            for rel in sample_notes(notes, per_vault_scan) {
                let file = format!("{rel}.md");
                let Ok(Some(text)) = v.read(&file) else { continue };
                let meta = extract_meta(&rel, &text);
                let (_, _, body) = split_frontmatter(&text);
                let folder = rel.split_once('/').map(|(f, _)| f.to_string()).unwrap_or_else(|| "Racine".into());
                let secret = vcfg.sensitivity_of(&rel) == Sensitivity::Secret;
                let excerpt = if secret {
                    "Note confidentielle (dossier secret — aperçu masqué dans le cortex).".into()
                } else {
                    let ex = first_excerpt(body);
                    if ex.is_empty() {
                        format!("Note dans {folder} ({}).", vcfg.id)
                    } else {
                        ex
                    }
                };
                let links = if secret { vec![] } else { wikilinks(body) };
                let words = body.split_whitespace().count();
                let updated_at = mtime_iso(&root.join(&file));
                let lower_rel = rel.to_lowercase();
                let is_moc = meta.note_type.as_deref().is_some_and(|t| t.eq_ignore_ascii_case("moc"))
                    || lower_rel.contains("index")
                    || lower_rel.contains("memory")
                    || lower_rel.contains("moc");
                let id = format!("{}::{rel}", vcfg.id);
                let mut tags: Vec<String> = meta.tags.into_iter().take(6).map(|t| format!("#{t}")).collect();
                if tags.is_empty() {
                    tags.push(format!("#{}", vcfg.id));
                }
                raw_nodes.push((
                    CortexNoteNode {
                        id,
                        vault: vcfg.id.clone(),
                        path: rel,
                        folder,
                        title: meta.title,
                        tags,
                        excerpt,
                        updated_at,
                        words,
                        in_links: 0,
                        out_links: 0,
                        is_hub: is_moc,
                    },
                    links,
                ));
            }
        }

        // Index de résolution des wikilinks par coffre (chemin exact puis nom de fichier non ambigu).
        let mut by_path: BTreeMap<(String, String), usize> = BTreeMap::new();
        let mut by_stem: BTreeMap<(String, String), Option<usize>> = BTreeMap::new();
        for (i, (node, _)) in raw_nodes.iter().enumerate() {
            by_path.insert((node.vault.clone(), node.path.to_lowercase()), i);
            let stem = node.path.rsplit('/').next().unwrap_or(&node.path).to_lowercase();
            by_stem.entry((node.vault.clone(), stem)).and_modify(|slot| *slot = None).or_insert(Some(i));
        }

        let mut resolved_edges: Vec<(usize, usize)> = Vec::new();
        let mut seen_edges: BTreeSet<(usize, usize)> = BTreeSet::new();
        let mut ambiguous_links = 0usize;
        let mut unresolved_links = 0usize;
        for (src_idx, (node, links)) in raw_nodes.iter().enumerate() {
            for target in links {
                let low = target.to_lowercase();
                if let Some(&dst_idx) = by_path.get(&(node.vault.clone(), low.clone())) {
                    if dst_idx != src_idx && seen_edges.insert((src_idx, dst_idx)) {
                        resolved_edges.push((src_idx, dst_idx));
                    }
                } else if !low.contains('/') {
                    match by_stem.get(&(node.vault.clone(), low)) {
                        Some(Some(dst_idx)) => {
                            if *dst_idx != src_idx && seen_edges.insert((src_idx, *dst_idx)) {
                                resolved_edges.push((src_idx, *dst_idx));
                            }
                        }
                        Some(None) => ambiguous_links += 1,
                        None => unresolved_links += 1,
                    }
                } else {
                    unresolved_links += 1;
                }
            }
        }
        for &(s, d) in &resolved_edges {
            raw_nodes[s].0.out_links += 1;
            raw_nodes[d].0.in_links += 1;
        }

        // Marque au moins 1 pôle par dossier (la note la plus connectée / MOC du dossier).
        let mut best_by_folder: BTreeMap<(String, String), (usize, usize)> = BTreeMap::new();
        for (i, (n, _)) in raw_nodes.iter().enumerate() {
            let deg = n.in_links + n.out_links + usize::from(n.is_hub) * 10;
            let key = (n.vault.clone(), n.folder.clone());
            best_by_folder
                .entry(key)
                .and_modify(|(best_i, best_deg)| {
                    if deg > *best_deg {
                        *best_i = i;
                        *best_deg = deg;
                    }
                })
                .or_insert((i, deg));
        }
        for (hub_i, _) in best_by_folder.into_values() {
            raw_nodes[hub_i].0.is_hub = true;
        }

        // Sélectionne jusqu'à `cap` notes (pôles d'abord, puis degré de connexion, puis fraîcheur).
        let mut order: Vec<usize> = (0..raw_nodes.len()).collect();
        order.sort_by(|&a, &b| {
            let na = &raw_nodes[a].0;
            let nb = &raw_nodes[b].0;
            nb.is_hub
                .cmp(&na.is_hub)
                .then_with(|| (nb.in_links + nb.out_links).cmp(&(na.in_links + na.out_links)))
                .then_with(|| nb.updated_at.cmp(&na.updated_at))
                .then_with(|| na.path.cmp(&nb.path))
        });
        if order.len() > cap {
            truncated = true;
            order.truncate(cap);
        }
        let kept: BTreeSet<usize> = order.iter().copied().collect();

        let nodes: Vec<CortexNoteNode> = order.iter().map(|&i| raw_nodes[i].0.clone()).collect();
        let edges: Vec<CortexNoteEdge> = resolved_edges
            .into_iter()
            .filter(|(s, d)| kept.contains(s) && kept.contains(d))
            .take(cap * 3)
            .map(|(s, d)| CortexNoteEdge { from: raw_nodes[s].0.id.clone(), to: raw_nodes[d].0.id.clone(), kind: "wikilink".into() })
            .collect();

        Ok(CortexGraphData { vaults: vaults_info, nodes, edges, total_notes, truncated, ambiguous_links, unresolved_links })
    }
}

#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use vk_config::{AppPaths, FolderCfg, Profile, VaultCfg};
    use vk_secrets::MemoryStore;

    #[test]
    fn sampled_graph_includes_small_folders_after_large_folders() {
        let mut notes: Vec<_> = (0..500).map(|i| format!("A/{i:03}")).collect();
        notes.push("Z/note".into());
        let sample = sample_notes(notes, 100);
        assert_eq!(sample.len(), 100);
        assert!(sample.iter().any(|note| note == "Z/note"));
    }

    #[test]
    fn cortex_graph_extracts_real_links_and_masks_secrets() {
        let dir = tempfile::tempdir().unwrap();
        let vroot = dir.path().join("vault");
        std::fs::create_dir_all(vroot.join("01-Cours")).unwrap();
        std::fs::create_dir_all(vroot.join("09-Secret")).unwrap();
        std::fs::write(
            vroot.join("01-Cours/Groupes.md"),
            "---\ntitle: Théorie des groupes\ntype: moc\ntags: [maths, algebre]\n---\n# Groupes\n\nVoir [[Anneaux]] pour la suite.\n",
        )
        .unwrap();
        std::fs::write(
            vroot.join("01-Cours/Anneaux.md"),
            "---\ntitle: Anneaux\ntags: [maths]\n---\n# Anneaux\n\nUn anneau étend un [[01-Cours/Groupes|groupe]] abélien.\n",
        )
        .unwrap();
        std::fs::write(vroot.join("09-Secret/Banque.md"), "---\ntitle: RIB\n---\n# RIB\n\nIBAN ultra secret FR76...\n").unwrap();

        let mut vcfg = VaultCfg::new_existing("main", &vroot.display().to_string(), &["01-Cours".into(), "09-Secret".into()]);
        vcfg.folders.insert("09-Secret".into(), FolderCfg { sensitivity: Some(Sensitivity::Secret), ..Default::default() });
        let mut p = Profile::default();
        p.vaults.push(vcfg);
        let paths = AppPaths { config_dir: dir.path().join("cfg"), data_dir: dir.path().join("data"), logs_dir: dir.path().join("logs") };
        paths.ensure().unwrap();
        p.save(&paths.profile()).unwrap();

        let eng = Engine::open(paths, dir.path().join("presets"), Arc::new(MemoryStore::default())).unwrap();
        let g = eng.cortex_graph(100).unwrap();
        assert_eq!(g.total_notes, 3);
        assert_eq!(g.nodes.len(), 3);
        assert_eq!(g.edges.len(), 2, "deux wikilinks réels attendus");
        assert!(!g.truncated);
        assert_eq!(g.ambiguous_links, 0);
        assert_eq!(g.unresolved_links, 0);
        let groupes = g.nodes.iter().find(|n| n.path == "01-Cours/Groupes").unwrap();
        assert_eq!(groupes.title, "Théorie des groupes");
        assert!(groupes.is_hub);
        assert_eq!(groupes.in_links, 1);
        assert_eq!(groupes.out_links, 1);

        let secret = g.nodes.iter().find(|n| n.path == "09-Secret/Banque").unwrap();
        assert!(!secret.excerpt.contains("FR76"), "un extrait secret ne doit jamais fuiter");
        assert!(secret.excerpt.contains("confidentielle"));
    }

    #[test]
    fn vk18_homonyms_explicit_path_and_unresolved_links() {
        let dir = tempfile::tempdir().unwrap();
        let vroot = dir.path().join("vault");
        std::fs::create_dir_all(vroot.join("A")).unwrap();
        std::fs::create_dir_all(vroot.join("B")).unwrap();
        std::fs::create_dir_all(vroot.join("Hub")).unwrap();
        std::fs::write(vroot.join("A/Notes.md"), "# Notes A\nContenu du dossier A.\n").unwrap();
        std::fs::write(vroot.join("B/Notes.md"), "# Notes B\nContenu du dossier B.\n").unwrap();
        std::fs::write(
            vroot.join("Hub/Index.md"),
            "# Index\n\nLien ambigu [[Notes]], lien explicite [[A/Notes]], et lien cassé [[Z/Absente]].\n",
        )
        .unwrap();

        let vcfg = VaultCfg::new_existing("main", &vroot.display().to_string(), &["A".into(), "B".into(), "Hub".into()]);
        let mut p = Profile::default();
        p.vaults.push(vcfg);
        let paths = AppPaths { config_dir: dir.path().join("cfg"), data_dir: dir.path().join("data"), logs_dir: dir.path().join("logs") };
        paths.ensure().unwrap();
        p.save(&paths.profile()).unwrap();

        let eng = Engine::open(paths, dir.path().join("presets"), Arc::new(MemoryStore::default())).unwrap();
        let g = eng.cortex_graph(100).unwrap();
        assert!(!g.truncated);
        assert_eq!(g.ambiguous_links, 1, "[[Notes]] doit être compté ambigu et non relié");
        assert_eq!(g.unresolved_links, 1, "[[Z/Absente]] doit être compté non résolu");
        assert_eq!(g.edges.len(), 1, "seul le lien explicite [[A/Notes]] doit produire une arête");
        assert_eq!(g.edges[0].from, "main::Hub/Index");
        assert_eq!(g.edges[0].to, "main::A/Notes");
    }

    #[test]
    fn vk18_large_vault_bounded_scan_marks_truncated_and_counts_out_of_sample_links() {
        let dir = tempfile::tempdir().unwrap();
        let vroot = dir.path().join("vault");
        std::fs::create_dir_all(vroot.join("A")).unwrap();
        std::fs::create_dir_all(vroot.join("Z")).unwrap();
        // Pour max_nodes = 24 -> cap = 24, read_budget = 400, per_vault_scan = 400, scan_limit = 800.
        // 820 notes dans A + 1 note dans Z dépassent largement scan_limit (800).
        std::fs::write(vroot.join("A/0000.md"), "# Racine\nLien hors échantillon : [[Z/Lointaine]].\n").unwrap();
        for i in 1..820 {
            std::fs::write(vroot.join(format!("A/{i:04}.md")), format!("# Note {i}\nTexte de la note {i}.\n")).unwrap();
        }
        std::fs::write(vroot.join("Z/Lointaine.md"), "# Lointaine\nNote au-delà de la borne de scan.\n").unwrap();

        let vcfg = VaultCfg::new_existing("main", &vroot.display().to_string(), &["A".into(), "Z".into()]);
        let mut p = Profile::default();
        p.vaults.push(vcfg);
        let paths = AppPaths { config_dir: dir.path().join("cfg"), data_dir: dir.path().join("data"), logs_dir: dir.path().join("logs") };
        paths.ensure().unwrap();
        p.save(&paths.profile()).unwrap();

        let eng = Engine::open(paths, dir.path().join("presets"), Arc::new(MemoryStore::default())).unwrap();
        let g = eng.cortex_graph(24).unwrap();
        assert!(g.truncated, "un coffre dépassant la borne de parcours doit être marqué truncated");
        assert!(g.total_notes <= 800, "le parcours disque doit rester borné (obtenu {})", g.total_notes);
        assert_eq!(g.nodes.len(), 24);
        assert!(g.unresolved_links >= 1, "le lien vers [[Z/Lointaine]] hors échantillon doit être compté non résolu");
    }
}
