//! Plusieurs coffres indépendants : un coffre = une config.
//!
//! * [`detect_vaults`] : un dossier choisi par l'utilisateur est-il un coffre (`.obsidian/`)
//!   ou contient-il plusieurs coffres ? Lecture seule, un niveau de profondeur.
//! * [`Profile::for_vault`] : profil effectif d'un coffre (surcharges LLM et types de notes).
//! * [`Profile::add_vault`], [`Profile::rename_vault`], [`Profile::remove_vault`] : opérations
//!   sur le profil seul — **jamais** sur les fichiers d'un coffre.

use crate::{expand_home, home_dir, FolderCfg, Profile, VaultCfg};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use vk_types::{ReviewPolicy, Sensitivity, VkError, VkResult};

/// Nombre maximal d'entrées lues dans un dossier parent (évite de scanner `~` entier).
const MAX_ENTRIES: usize = 500;

/// Un coffre Obsidian trouvé sur le disque.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultCandidate {
    /// Chemin à enregistrer dans le profil (`~/…` quand il est sous le dossier personnel).
    pub path: String,
    /// Nom du dossier (ce qu'Obsidian affiche).
    pub name: String,
    /// Identifiant proposé (unique dans le profil).
    pub suggested_id: String,
    /// Dossiers de premier niveau (hors dossiers cachés), importés comme dossiers autorisés.
    pub folders: Vec<String>,
    /// Id du coffre du profil qui pointe déjà ici.
    pub already: Option<String>,
}

/// Résultat de [`detect_vaults`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum VaultDetection {
    /// Le dossier choisi est lui-même un coffre.
    Vault { vault: VaultCandidate },
    /// Le dossier contient un ou plusieurs coffres (un niveau plus bas).
    Parent { vaults: Vec<VaultCandidate> },
    /// Ni coffre ni parent de coffre.
    None { reason: String },
}

/// Ce qui mène à un coffre (affiché sur sa carte, bloque sa suppression).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultRefs {
    pub is_default: bool,
    /// Dossiers suivis rattachés (ids).
    pub watchers: Vec<String>,
    /// Règles d'aiguillage qui y envoient (motifs).
    pub rules: Vec<String>,
    /// Mémoire des sessions d'agents (`capture.vault`).
    pub agent_memory: bool,
    /// Préférences personnelles (`capture.prefs_vault`).
    pub preferences: bool,
}

impl VaultRefs {
    /// Références qui empêchent de retirer le coffre (le rôle « par défaut » se déplace seul).
    pub fn blocking(&self) -> Vec<String> {
        let mut out: Vec<String> = self.watchers.iter().map(|w| format!("dossier suivi « {w} »")).collect();
        out.extend(self.rules.iter().map(|r| format!("règle « {r} »")));
        if self.agent_memory {
            out.push("mémoire des agents".into());
        }
        if self.preferences {
            out.push("préférences".into());
        }
        out
    }
}

/// État disque d'un coffre du profil (affiché sur sa carte).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VaultHealth {
    pub id: String,
    /// Le dossier existe.
    pub exists: bool,
    /// Il contient `.obsidian/` (c'est bien un coffre ouvert par Obsidian).
    pub obsidian: bool,
    pub refs: VaultRefs,
}

/// Chemin lisible et portable : `~/…` sous le dossier personnel. Répare aussi la
/// saisie fautive `~/Users/moi/…` (chemin absolu préfixé par `~`).
pub fn normalize_vault_path(raw: &str) -> String {
    let raw = raw.trim();
    let home = home_dir();
    let home_str = home.as_ref().map(|h| h.to_string_lossy().trim_end_matches('/').to_string());
    if let (Some(rest), Some(h)) = (raw.strip_prefix('~'), home_str.as_deref()) {
        // `~/Users/moi/x` où `/Users/moi` est le dossier personnel → `~/x`.
        if let Some(inner) = rest.strip_prefix(h) {
            if inner.is_empty() || inner.starts_with('/') {
                return format!("~{inner}");
            }
        }
        return raw.to_string();
    }
    if let Some(h) = home_str.as_deref() {
        if let Some(inner) = raw.strip_prefix(h) {
            if inner.is_empty() || inner.starts_with('/') {
                return format!("~{}", inner.trim_end_matches('/'));
            }
        }
    }
    raw.trim_end_matches('/').to_string()
}

fn is_vault(dir: &Path) -> bool {
    dir.join(".obsidian").is_dir()
}

fn top_folders(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .take(MAX_ENTRIES)
                .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
                .filter_map(|e| e.file_name().to_str().map(String::from))
                .filter(|n| !n.starts_with('.') && vk_types::distill::is_safe_relative(n))
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

/// Identifiant proposé : minuscules, `[a-z0-9-_]`, sans le suffixe « vault ».
pub fn suggest_id(name: &str) -> String {
    let lower = name.to_lowercase();
    let mut id: String = lower
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            c if c.is_ascii_alphanumeric() || c == '-' || c == '_' => c,
            _ => '-',
        })
        .collect();
    for suffix in ["-vault", "_vault", "vault"] {
        if id.len() > suffix.len() && id.ends_with(suffix) {
            id.truncate(id.len() - suffix.len());
            break;
        }
    }
    let id = id.trim_matches('-').chars().take(48).collect::<String>();
    if id.is_empty() {
        "coffre".into()
    } else {
        id
    }
}

fn unique_id(base: &str, taken: &mut Vec<String>) -> String {
    let mut id = base.to_string();
    let mut n = 2;
    while taken.contains(&id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    taken.push(id.clone());
    id
}

/// Un dossier est-il un coffre, ou contient-il des coffres ? Lecture seule.
pub fn detect_vaults(profile: &Profile, dir: &str) -> VaultDetection {
    let path = normalize_vault_path(dir);
    let root = expand_home(&path);
    if !root.is_dir() {
        return VaultDetection::None { reason: format!("dossier introuvable : {}", root.display()) };
    }
    let mut taken: Vec<String> = profile.vaults.iter().map(|v| v.id.clone()).collect();
    let mut candidate = |p: &Path| {
        let display = normalize_vault_path(&p.to_string_lossy());
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("coffre").to_string();
        let already = profile.vaults.iter().find(|v| v.root() == expand_home(&display)).map(|v| v.id.clone());
        let suggested_id = match &already {
            Some(id) => id.clone(),
            None => unique_id(&suggest_id(&name), &mut taken),
        };
        VaultCandidate { folders: top_folders(p), path: display, name, suggested_id, already }
    };
    let mut children: Vec<_> = std::fs::read_dir(&root)
        .map(|rd| rd.flatten().take(MAX_ENTRIES).map(|e| e.path()).filter(|p| p.is_dir() && is_vault(p)).collect())
        .unwrap_or_default();
    children.sort();
    // Des coffres un niveau plus bas l'emportent sur un `.obsidian/` du dossier lui-même
    // (ex. `~/Obsidian` ouvert un jour dans Obsidian) : on n'enregistre pas de coffres imbriqués.
    if !children.is_empty() {
        return VaultDetection::Parent { vaults: children.iter().map(|p| candidate(p)).collect() };
    }
    if is_vault(&root) {
        return VaultDetection::Vault { vault: candidate(&root) };
    }
    VaultDetection::None { reason: "aucun dossier `.obsidian/` ici ni un niveau plus bas".into() }
}

impl VaultCfg {
    /// Config par défaut d'un coffre existant ajouté depuis l'écran Coffres :
    /// revue manuelle, privée, dossiers de premier niveau autorisés.
    pub fn new_existing(id: &str, path: &str, folders: &[String]) -> Self {
        let inbox = folders.iter().find(|f| f.to_lowercase().contains("inbox")).cloned().unwrap_or_else(|| "00-Inbox".into());
        let archive = folders.iter().find(|f| f.to_lowercase().contains("archive")).cloned().unwrap_or_else(|| "99-Archives".into());
        Self {
            id: id.into(),
            path: normalize_vault_path(path),
            archive_dir: archive,
            inbox_dir: inbox,
            sensitivity: Sensitivity::Private,
            policy: ReviewPolicy::Review,
            auto_threshold: 0.8,
            git_snapshot: false,
            git_backup: false,
            git_push: false,
            desc: None,
            gardened: true,
            folders: folders.iter().map(|f| (f.clone(), FolderCfg::default())).collect(),
            graph_groups: vec![],
            llm_policy: None,
            llm_routing: BTreeMap::new(),
            note_types: BTreeMap::new(),
        }
    }
}

impl Profile {
    /// Coffre par défaut : `default_vault` s'il existe, sinon le premier.
    pub fn default_vault_id(&self) -> Option<&str> {
        self.default_vault.as_deref().filter(|d| self.vault(d).is_some()).or_else(|| self.vaults.first().map(|v| v.id.as_str()))
    }

    /// Profil effectif pour un coffre : ses surcharges (`llm_policy`, `llm_routing`,
    /// `note_types`) remplacent les réglages globaux. Coffre inconnu ⇒ profil inchangé.
    pub fn for_vault(&self, id: &str) -> Profile {
        let mut p = self.clone();
        if let Some(v) = self.vault(id) {
            if let Some(pol) = v.llm_policy {
                p.llm.policy = pol;
            }
            p.llm.routing.extend(v.llm_routing.clone());
            p.note_types.extend(v.note_types.clone());
        }
        p
    }

    /// État disque + références de chaque coffre, dans l'ordre du profil.
    pub fn vaults_health(&self) -> Vec<VaultHealth> {
        self.vaults
            .iter()
            .map(|v| {
                let root = v.root();
                VaultHealth { id: v.id.clone(), exists: root.is_dir(), obsidian: is_vault(&root), refs: self.vault_refs(&v.id) }
            })
            .collect()
    }

    /// Ce qui mène à un coffre.
    pub fn vault_refs(&self, id: &str) -> VaultRefs {
        VaultRefs {
            is_default: self.default_vault_id() == Some(id),
            watchers: self.watchers.iter().filter(|w| w.vault == id).map(|w| w.id.clone()).collect(),
            rules: self.routing.rules.iter().filter(|r| r.vault.as_deref() == Some(id)).map(|r| r.pattern.clone()).collect(),
            agent_memory: self.capture.vault.as_deref() == Some(id),
            preferences: self.capture.prefs_vault.as_deref() == Some(id),
        }
    }

    /// Ajoute un coffre ; refuse un id pris ou un chemin déjà enregistré.
    pub fn add_vault(&mut self, v: VaultCfg) -> VkResult<()> {
        if self.vault(&v.id).is_some() {
            return Err(VkError::Config(format!("l'identifiant « {} » est déjà pris", v.id)));
        }
        if let Some(o) = self.vaults.iter().find(|o| o.root() == v.root()) {
            return Err(VkError::Config(format!("{} est déjà enregistré sous « {} »", v.path, o.id)));
        }
        // Coffres imbriqués : une écriture dans l'un toucherait l'autre.
        if let Some(o) = self.vaults.iter().find(|o| o.root().starts_with(v.root()) || v.root().starts_with(o.root())) {
            return Err(VkError::Config(format!("{} chevauche le coffre « {} » ({}) : pas de coffres imbriqués", v.path, o.id, o.path)));
        }
        self.vaults.push(v);
        Ok(())
    }

    /// Renomme un coffre et toutes ses références (dossiers suivis, règles, capture, défaut).
    pub fn rename_vault(&mut self, old: &str, new: &str) -> VkResult<()> {
        if old == new {
            return Ok(());
        }
        if !crate::valid_id(new) {
            return Err(VkError::Config(format!("identifiant invalide « {new} » (lettres, chiffres, - et _)")));
        }
        if self.vault(new).is_some() {
            return Err(VkError::Config(format!("l'identifiant « {new} » est déjà pris")));
        }
        let v = self.vaults.iter_mut().find(|v| v.id == old).ok_or_else(|| VkError::Config(format!("coffre inconnu : {old}")))?;
        v.id = new.into();
        let swap = |x: &mut Option<String>| {
            if x.as_deref() == Some(old) {
                *x = Some(new.into());
            }
        };
        for w in self.watchers.iter_mut().filter(|w| w.vault == old) {
            w.vault = new.into();
        }
        for r in &mut self.routing.rules {
            swap(&mut r.vault);
        }
        swap(&mut self.capture.vault);
        swap(&mut self.capture.prefs_vault);
        swap(&mut self.default_vault);
        Ok(())
    }

    /// Retire un coffre **du profil** (aucun fichier touché). Refusé tant qu'une source,
    /// une règle ou la capture y mène : on ne casse jamais un chemin d'ingestion en douce.
    pub fn remove_vault(&mut self, id: &str) -> VkResult<()> {
        if self.vault(id).is_none() {
            return Err(VkError::Config(format!("coffre inconnu : {id}")));
        }
        let blocking = self.vault_refs(id).blocking();
        if !blocking.is_empty() {
            return Err(VkError::Config(format!("« {id} » est encore utilisé par : {}", blocking.join(", "))));
        }
        self.vaults.retain(|v| v.id != id);
        if self.default_vault.as_deref() == Some(id) {
            self.default_vault = None;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RoutingRule, WatcherCfg};

    fn profile(ids: &[(&str, &str)]) -> Profile {
        let mut p = Profile::default();
        for (id, path) in ids {
            p.vaults.push(VaultCfg::new_existing(id, path, &["01-Cours".into()]));
        }
        p
    }

    fn watcher(id: &str, vault: &str) -> WatcherCfg {
        toml::from_str(&format!("id='{id}'\npath='/tmp/w'\nvault='{vault}'\n")).unwrap()
    }

    #[test]
    fn detecte_un_coffre_et_un_parent_de_coffres() {
        let d = tempfile::tempdir().unwrap();
        for v in ["PersonalVault", "ULBVault", "AgentMemory"] {
            std::fs::create_dir_all(d.path().join(v).join(".obsidian")).unwrap();
            std::fs::create_dir_all(d.path().join(v).join("01-Cours")).unwrap();
        }
        std::fs::create_dir_all(d.path().join("pas-un-coffre")).unwrap();
        let p = profile(&[("perso", "/ailleurs")]);
        match detect_vaults(&p, &d.path().to_string_lossy()) {
            VaultDetection::Parent { vaults } => {
                let ids: Vec<_> = vaults.iter().map(|v| v.suggested_id.as_str()).collect();
                assert_eq!(ids, ["agentmemory", "personal", "ulb"]);
                assert_eq!(vaults[0].folders, ["01-Cours"], "dossiers cachés ignorés");
            }
            other => panic!("{other:?}"),
        }
        let one = d.path().join("ULBVault");
        assert!(matches!(detect_vaults(&p, &one.to_string_lossy()), VaultDetection::Vault { .. }));
        let none = d.path().join("pas-un-coffre");
        assert!(matches!(detect_vaults(&p, &none.to_string_lossy()), VaultDetection::None { .. }));
    }

    #[test]
    fn parent_ouvert_dans_obsidian_reste_un_parent() {
        // Cas réel : `~/Obsidian` a son propre `.obsidian/` et contient les 3 coffres.
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join(".obsidian")).unwrap();
        for v in ["A", "B"] {
            std::fs::create_dir_all(d.path().join(v).join(".obsidian")).unwrap();
        }
        match detect_vaults(&Profile::default(), &d.path().to_string_lossy()) {
            VaultDetection::Parent { vaults } => assert_eq!(vaults.len(), 2),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn refuse_les_coffres_imbriques() {
        let mut p = profile(&[("etude", "/c/Obsidian/ULB")]);
        let err = p.add_vault(VaultCfg::new_existing("tout", "/c/Obsidian", &[])).unwrap_err();
        assert!(err.to_string().contains("imbriqués"), "{err}");
        assert!(p.add_vault(VaultCfg::new_existing("sous", "/c/Obsidian/ULB/BA1", &[])).is_err());
        p.add_vault(VaultCfg::new_existing("voisin", "/c/Obsidian/ULB2", &[])).unwrap();
    }

    #[test]
    fn detection_signale_un_coffre_deja_enregistre() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("V").join(".obsidian")).unwrap();
        let p = profile(&[("etude", &d.path().join("V").to_string_lossy())]);
        match detect_vaults(&p, &d.path().to_string_lossy()) {
            VaultDetection::Parent { vaults } => assert_eq!(vaults[0].already.as_deref(), Some("etude")),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn id_propose_unique_et_lisible() {
        assert_eq!(suggest_id("PersonalVault"), "personal");
        assert_eq!(suggest_id("Études 2026"), "etudes-2026");
        assert_eq!(suggest_id("Vault"), "vault");
        let mut taken = vec!["perso".to_string()];
        assert_eq!(unique_id("perso", &mut taken), "perso-2");
    }

    #[test]
    fn chemin_normalise_sous_le_dossier_personnel() {
        let home = home_dir().unwrap().to_string_lossy().to_string();
        assert_eq!(normalize_vault_path(&format!("{home}/Obsidian/ULB/")), "~/Obsidian/ULB");
        assert_eq!(normalize_vault_path(&format!("~{home}/Obsidian/ULB")), "~/Obsidian/ULB", "saisie `~/Users/moi/…` réparée");
        assert_eq!(normalize_vault_path("~/Obsidian/ULB"), "~/Obsidian/ULB");
        assert_eq!(normalize_vault_path("/Volumes/X/V"), "/Volumes/X/V");
    }

    #[test]
    fn renommer_met_a_jour_toutes_les_references() {
        let mut p = profile(&[("main", "/a"), ("dev", "/b")]);
        p.watchers.push(watcher("ulb", "main"));
        p.routing.rules.push(RoutingRule {
            pattern: "tp".into(),
            on: "name".into(),
            action: "route".into(),
            vault: Some("main".into()),
            folder: Some("01-Cours".into()),
            note_type: None,
            write_action: None,
        });
        p.capture.prefs_vault = Some("main".into());
        p.default_vault = Some("main".into());
        p.rename_vault("main", "etude").unwrap();
        assert!(p.vault("main").is_none() && p.vault("etude").is_some());
        assert_eq!(p.watchers[0].vault, "etude");
        assert_eq!(p.routing.rules[0].vault.as_deref(), Some("etude"));
        assert_eq!(p.capture.prefs_vault.as_deref(), Some("etude"));
        assert_eq!(p.default_vault.as_deref(), Some("etude"));
        assert!(p.validate().is_empty(), "{:?}", p.validate());
        assert!(p.rename_vault("etude", "dev").is_err(), "id déjà pris");
        assert!(p.rename_vault("etude", "a b").is_err(), "id invalide");
    }

    #[test]
    fn retirer_refuse_si_une_source_y_mene() {
        let mut p = profile(&[("perso", "/a"), ("dev", "/b")]);
        p.watchers.push(watcher("w", "perso"));
        p.capture.vault = Some("dev".into());
        let err = p.remove_vault("perso").unwrap_err().to_string();
        assert!(err.contains("dossier suivi « w »"), "{err}");
        assert!(p.remove_vault("dev").unwrap_err().to_string().contains("mémoire des agents"));
        p.watchers.clear();
        p.default_vault = Some("perso".into());
        p.remove_vault("perso").unwrap();
        assert_eq!(p.default_vault, None);
        assert_eq!(p.default_vault_id(), Some("dev"));
    }

    #[test]
    fn ajouter_refuse_doublons_d_id_et_de_chemin() {
        let mut p = profile(&[("perso", "/a")]);
        assert!(p.add_vault(VaultCfg::new_existing("perso", "/z", &[])).is_err());
        assert!(p.add_vault(VaultCfg::new_existing("autre", "/a", &[])).is_err());
        p.add_vault(VaultCfg::new_existing("dev", "/b", &["00-Inbox".into(), "99-Archives".into()])).unwrap();
        let dev = p.vault("dev").unwrap();
        assert_eq!((dev.inbox_dir.as_str(), dev.archive_dir.as_str()), ("00-Inbox", "99-Archives"));
    }

    #[test]
    fn sante_signale_un_chemin_casse() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join(".obsidian")).unwrap();
        let p = profile(&[("ok", &d.path().to_string_lossy()), ("casse", "/nulle/part")]);
        let h = p.vaults_health();
        assert!(h[0].exists && h[0].obsidian && h[0].refs.is_default);
        assert!(!h[1].exists && !h[1].obsidian);
    }

    #[test]
    fn defaut_explicite_sinon_premier() {
        let mut p = profile(&[("perso", "/a"), ("dev", "/b")]);
        assert_eq!(p.default_vault_id(), Some("perso"));
        p.default_vault = Some("dev".into());
        assert_eq!(p.default_vault_id(), Some("dev"));
        p.default_vault = Some("fantome".into());
        assert!(p.validate().iter().any(|e| e.contains("default_vault")));
    }

    #[test]
    fn surcharges_par_coffre() {
        let mut p = profile(&[("perso", "/a"), ("dev", "/b")]);
        p.llm.policy = crate::LlmPolicy::CloudFirst;
        p.note_types.insert("note".into(), crate::NoteTypeCfg { required: vec!["title".into()] });
        let perso = p.vaults.iter_mut().find(|v| v.id == "perso").unwrap();
        perso.llm_policy = Some(crate::LlmPolicy::LocalOnly);
        perso.note_types.insert("note".into(), crate::NoteTypeCfg { required: vec!["title".into(), "date".into()] });
        assert_eq!(p.for_vault("perso").llm.policy, crate::LlmPolicy::LocalOnly);
        assert_eq!(p.for_vault("perso").required_fields("note"), ["title", "date"]);
        assert_eq!(p.for_vault("dev").llm.policy, crate::LlmPolicy::CloudFirst);
        assert_eq!(p.for_vault("dev").required_fields("note"), ["title"]);
        // Aller-retour TOML : les surcharges survivent, un coffre sans surcharge reste sobre.
        let text = p.to_toml().unwrap();
        assert!(text.contains("llm_policy = \"local_only\""));
        assert_eq!(Profile::parse(&text).unwrap(), p);
    }
}
