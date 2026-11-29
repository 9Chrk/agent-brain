//! Sauvegarde `git` des coffres (`vk backup`, port de `hooks/git_backup_vaults.sh`).
//!
//! Pour chaque coffre `git_backup = true` : commit local de l'état courant
//! (`vk_agents::git::backup`, sans réseau). Si en plus `git_push = true` et que
//! l'appelant l'autorise, synchronisation avec `origin` (`vk_agents::git::sync_remote`,
//! seule exception réseau hors `vk-llm`, ADR 0007), tracée dans l'audit réseau.

use crate::Engine;
use serde::Serialize;
use vk_types::{now_iso, EgressRecord, Sensitivity, VkError, VkResult};

/// Résultat de la sauvegarde d'un coffre.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct VaultBackup {
    pub vault: String,
    /// Fichiers commités (0 : rien à sauvegarder).
    pub files: usize,
    pub committed: bool,
    /// Pas de dépôt git dans le coffre : ignoré (jamais de `git init` ici).
    pub skipped_no_repo: bool,
    /// `Some(true)` poussé, `Some(false)` sans `origin`, `None` push non demandé.
    pub pushed: Option<bool>,
    /// Erreur éventuelle (les autres coffres sont quand même traités).
    pub error: Option<String>,
}

impl VaultBackup {
    /// Résumé de la sauvegarde, partagé par la CLI et le bureau.
    pub fn summary(&self) -> String {
        let state = if let Some(error) = &self.error {
            format!("✗ {error}")
        } else if self.skipped_no_repo {
            "ignoré (pas de dépôt git)".into()
        } else if self.committed {
            format!("{} fichier(s) commité(s)", self.files)
        } else {
            "rien à sauvegarder".into()
        };
        let push = match self.pushed {
            Some(true) => " · poussé",
            Some(false) => " · pas de remote origin",
            None => "",
        };
        state + push
    }
}

impl Engine {
    /// Sauvegarde les coffres `git_backup = true` (ou seulement `vault`). `push = false`
    /// interdit toute synchronisation distante, même pour un coffre `git_push = true`.
    pub fn backup(&self, vault: Option<&str>, push: bool) -> VkResult<Vec<VaultBackup>> {
        let profile = self.profile();
        if let Some(v) = vault {
            let cfg = profile.vault(v).ok_or_else(|| VkError::Config(format!("coffre inconnu : {v}")))?;
            if !cfg.git_backup {
                return Err(VkError::Config(format!("{v} : git_backup n'est pas activé dans le profil")));
            }
        }
        let host = hostname();
        let mut out = vec![];
        for cfg in profile.vaults.iter().filter(|c| c.git_backup && vault.is_none_or(|v| v == c.id)) {
            let mut r =
                VaultBackup { vault: cfg.id.clone(), files: 0, committed: false, skipped_no_repo: false, pushed: None, error: None };
            let vault_handle = match self.open_vault(&cfg.id) {
                Ok(v) => v,
                Err(e) => {
                    r.error = Some(e.to_string());
                    out.push(r);
                    continue;
                }
            };
            let _vlock = match vault_handle.lock_guard() {
                Ok(g) => g,
                Err(e) => {
                    r.error = Some(e.to_string());
                    out.push(r);
                    continue;
                }
            };
            let root = vault_handle.root().to_path_buf();
            let stamp = now_iso().chars().take(16).collect::<String>().replace('T', " ");
            match vk_agents::git::backup(&root, &format!("Auto-backup {host} {stamp}")) {
                Ok(b) => {
                    r.files = b.files;
                    r.committed = b.committed;
                    r.skipped_no_repo = b.skipped_no_repo;
                }
                Err(e) => r.error = Some(e.to_string()),
            }
            if push && cfg.git_push && r.error.is_none() && !r.skipped_no_repo {
                let secret_scope = cfg.sensitivity == Sensitivity::Secret
                    || cfg.folders.values().any(|folder| folder.sensitivity == Some(Sensitivity::Secret))
                    || profile.watchers.iter().any(|watcher| watcher.vault == cfg.id && watcher.sensitivity == Some(Sensitivity::Secret));
                let res = if secret_scope {
                    // Le push publie l'historique complet. Un filtre sur les seuls fichiers courants
                    // ne protégerait ni les anciennes révisions ni les contenus déjà indexés.
                    Err(VkError::Sensitivity("sauvegarde distante refusée : coffre, dossier ou source marqué secret".into()))
                } else {
                    vk_agents::git::sync_remote(&root)
                };
                let (allowed, reason) = match &res {
                    Ok(s) if s.skipped_no_origin => (true, "git : pas de remote origin, rien poussé".to_string()),
                    Ok(s) => (true, format!("git push origin {} ({})", s.branch, cfg.id)),
                    Err(e) => (false, format!("git push échoué ({}) : {e}", cfg.id)),
                };
                let _ = self.queue.record_egress(&EgressRecord {
                    at: now_iso(),
                    provider: "git".into(),
                    host: "origin".into(),
                    bytes_out: 0,
                    bytes_in: 0,
                    tokens: 0,
                    payload_sha256: String::new(),
                    allowed,
                    reason,
                });
                match res {
                    Ok(s) => r.pushed = Some(!s.skipped_no_origin),
                    Err(e) => r.error = Some(e.to_string()),
                }
            }
            if let Some(e) = &r.error {
                self.hub.log("warn", format!("sauvegarde git {} : {e}", cfg.id));
            }
            out.push(r);
        }
        Ok(out)
    }
}

/// Nom court de la machine, sans sous-process (variables d'environnement usuelles).
fn hostname() -> String {
    ["HOSTNAME", "COMPUTERNAME"]
        .iter()
        .find_map(|k| std::env::var(k).ok().filter(|s| !s.is_empty()))
        .map(|h| h.split('.').next().unwrap_or("").to_string())
        .unwrap_or_else(|| "machine".into())
}
