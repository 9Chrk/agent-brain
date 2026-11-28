//! Presets d'usage : règles préfaites (dossiers + routage) ajoutables à tout moment.
//!
//! Un preset est un fragment `presets/profiles/<id>.toml` qui porte une table `[preset]`
//! (`name`, `summary`, `audience`, `order`) : c'est elle qui le distingue d'une simple
//! structure (para, zettel…). Le QCM le fusionne tel quel (`merge`), l'écran Règles l'ajoute
//! ici, **sans rien écraser** : dossiers déjà présents laissés intacts, règles déjà présentes
//! ignorées, nouvelles règles placées après celles de l'utilisateur.
//!
//! Un preset d'usage ne contient que `[preset]`, `[[vaults]]` (dossiers) et `[[routing.rules]]`.
//! Pas de `[[llm.routes]]` : une route exige un fournisseur déclaré, donc un preset qui en
//! porterait rendrait le profil invalide tant que ce fournisseur n'existe pas. Les actions du
//! lot D passent par `write_action` d'une règle, qui n'a besoin d'aucun fournisseur.

use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;
use vk_config::{FolderCfg, Profile, RoutingCfg};
use vk_types::{PresetDiff, PresetInfo, PresetRuleBrief, VkError, VkResult};

#[derive(Debug, Deserialize)]
struct Meta {
    name: String,
    summary: String,
    #[serde(default)]
    audience: String,
    #[serde(default = "default_order")]
    order: u32,
}

fn default_order() -> u32 {
    100
}

#[derive(Debug, Deserialize)]
struct FragVault {
    #[serde(default)]
    folders: BTreeMap<String, FolderCfg>,
}

#[derive(Debug, Deserialize)]
struct Fragment {
    preset: Meta,
    #[serde(default)]
    vaults: Vec<FragVault>,
    #[serde(default)]
    routing: RoutingCfg,
}

impl Fragment {
    fn folders(&self) -> BTreeMap<String, FolderCfg> {
        self.vaults.iter().flat_map(|v| v.folders.clone()).collect()
    }
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn load(presets_dir: &Path, id: &str) -> VkResult<Fragment> {
    if !valid_id(id) {
        return Err(VkError::Config(format!("preset invalide : {id}")));
    }
    let file = presets_dir.join("profiles").join(format!("{id}.toml"));
    let text = std::fs::read_to_string(&file).map_err(|e| VkError::Config(format!("preset {id} : {e}")))?;
    let frag: Fragment = toml::from_str(&text).map_err(|e| VkError::Config(format!("preset {id} : {e}")))?;
    Ok(frag)
}

/// Ajoute `frag` au profil sans rien écraser ; renvoie le profil et ce qui a changé.
fn plan(profile: &Profile, id: &str, frag: &Fragment) -> VkResult<(Profile, PresetDiff)> {
    let mut p = profile.clone();
    let vault_id = p.default_vault_id().ok_or_else(|| VkError::Config("aucun coffre configuré".into()))?.to_string();
    let vault = p.vaults.iter_mut().find(|v| v.id == vault_id).ok_or_else(|| VkError::Config("aucun coffre configuré".into()))?;
    let mut diff = PresetDiff {
        id: id.into(),
        name: frag.preset.name.clone(),
        added_folders: vec![],
        kept_folders: vec![],
        added_rules: vec![],
        skipped_rules: 0,
    };
    for (name, cfg) in frag.folders() {
        if vault.folders.contains_key(&name) {
            diff.kept_folders.push(name);
        } else {
            vault.folders.insert(name.clone(), cfg);
            diff.added_folders.push(name);
        }
    }
    for rule in &frag.routing.rules {
        let exists = p.routing.rules.iter().any(|r| r.pattern == rule.pattern && r.on == rule.on);
        if exists {
            diff.skipped_rules += 1;
            continue;
        }
        let mut r = rule.clone();
        if r.vault.is_some() {
            r.vault = Some(vault_id.clone());
        }
        diff.added_rules.push(PresetRuleBrief {
            pattern: r.pattern.clone(),
            folder: r.folder.clone(),
            write_action: r.write_action.clone(),
        });
        p.routing.rules.push(r);
    }
    let errs = p.validate();
    if !errs.is_empty() {
        return Err(VkError::Config(format!("preset {id} : {}", errs.join(" ; "))));
    }
    Ok((p, diff))
}

/// Liste les presets d'usage de `presets_dir/profiles/` (ceux qui portent `[preset]`),
/// dans l'ordre voulu, avec leur état par rapport à `profile`.
pub fn list_usage_presets(presets_dir: &Path, profile: &Profile) -> VkResult<Vec<PresetInfo>> {
    let rd = std::fs::read_dir(presets_dir.join("profiles")).map_err(|e| VkError::Config(e.to_string()))?;
    let mut out: Vec<(u32, PresetInfo)> = vec![];
    for entry in rd.flatten() {
        let path = entry.path();
        let (Some(stem), Some("toml")) = (path.file_stem().and_then(|s| s.to_str()), path.extension().and_then(|s| s.to_str())) else {
            continue;
        };
        let Ok(frag) = load(presets_dir, stem) else { continue };
        let applied = plan(profile, stem, &frag).map(|(_, d)| d.is_empty()).unwrap_or(false);
        out.push((
            frag.preset.order,
            PresetInfo {
                id: stem.into(),
                name: frag.preset.name.clone(),
                summary: frag.preset.summary.clone(),
                audience: frag.preset.audience.clone(),
                folders: frag.folders().len() as u32,
                rules: frag.routing.rules.len() as u32,
                applied,
            },
        ));
    }
    out.sort_by(|a, b| (a.0, &a.1.name).cmp(&(b.0, &b.1.name)));
    Ok(out.into_iter().map(|(_, i)| i).collect())
}

/// Aperçu : ce que l'ajout du preset changerait, sans rien modifier.
pub fn preview_usage_preset(presets_dir: &Path, profile: &Profile, id: &str) -> VkResult<PresetDiff> {
    let frag = load(presets_dir, id)?;
    plan(profile, id, &frag).map(|(_, d)| d)
}

/// Ajoute le preset au profil (idempotent). L'appelant enregistre le profil via `vk-config`.
pub fn apply_usage_preset(presets_dir: &Path, profile: &Profile, id: &str) -> VkResult<(Profile, PresetDiff)> {
    let frag = load(presets_dir, id)?;
    plan(profile, id, &frag)
}

#[cfg(test)]
#[path = "presets_tests.rs"]
mod tests;
