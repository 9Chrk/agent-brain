//! Sauvegarde `git` des coffres (`vk backup`, port de `hooks/git_backup_vaults.sh`).
//!
//! Pour chaque coffre `git_backup = true` : commit local de l'état courant
//! (`vk_agents::git::backup`, sans réseau). Si en plus `git_push = true` et que
//! l'appelant l'autorise, synchronisation avec `origin` (`vk_agents::git::sync_remote`,
//! seule exception réseau hors `vk-llm`, ADR 0007), tracée dans l'audit réseau.

use crate::Engine;
use serde::{Deserialize, Serialize};
use vk_types::{now_iso, EgressRecord, Sensitivity, VkError, VkResult};

/// Résultat de la sauvegarde d'un coffre.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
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
        self.backup_with_audit(vault, push, |rec| self.queue.record_egress(rec))
    }

    fn backup_with_audit<F>(&self, vault: Option<&str>, push: bool, mut record_egress: F) -> VkResult<Vec<VaultBackup>>
    where
        F: FnMut(&EgressRecord) -> VkResult<()>,
    {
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
            // Rien de neuf (ni commit, ni commit en attente) : pas de pull/push à vide toutes les heures.
            if push && cfg.git_push && r.error.is_none() && !r.skipped_no_repo && (r.committed || vk_agents::git::has_unpushed(&root)) {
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
                let audit_res = record_egress(&EgressRecord {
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
                if let Err(err) = audit_res {
                    let msg = format!("audit réseau non persisté ({}) : {err}", cfg.id);
                    self.hub.log("error", &msg);
                    match &mut r.error {
                        Some(existing) => {
                            existing.push_str(" ; ");
                            existing.push_str(&msg);
                        }
                        None => r.error = Some(msg),
                    }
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

#[cfg(test)]
#[allow(clippy::disallowed_methods)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::Arc;
    use vk_config::AppPaths;
    use vk_types::Event;

    fn backup_engine(d: &std::path::Path, git_push: bool, secret: bool) -> (Arc<Engine>, PathBuf) {
        let vault = d.join("Coffre");
        std::fs::create_dir_all(&vault).unwrap();
        let paths = AppPaths::under(&d.join("app"));
        paths.ensure().unwrap();
        let sens = if secret { "sensitivity = \"secret\"\n" } else { "" };
        std::fs::write(
            paths.profile(),
            format!(
                "version = 1\n[[vaults]]\nid = \"main\"\npath = '{}'\npolicy = \"review\"\ngit_backup = true\ngit_push = {git_push}\n{sens}",
                vault.display()
            ),
        )
        .unwrap();
        let presets = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../presets");
        (Engine::open(paths, presets, Arc::new(vk_secrets::MemoryStore::default())).unwrap(), vault)
    }

    #[test]
    fn vk13_vault_backup_serde_roundtrip() {
        let orig = VaultBackup { vault: "main".into(), files: 3, committed: true, skipped_no_repo: false, pushed: Some(true), error: None };
        let encoded = serde_json::to_string(&orig).unwrap();
        let decoded: VaultBackup = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, orig);
    }

    #[test]
    fn backup_commit_clean_and_no_repo() {
        // 1. Pas de dépôt git : ignoré proprement sans créer `.git`.
        let d = tempfile::tempdir().unwrap();
        let (e, vault) = backup_engine(d.path(), false, false);
        std::fs::write(vault.join("a.md"), "# A\n").unwrap();
        let rep = e.backup(Some("main"), false).unwrap();
        assert_eq!(rep.len(), 1);
        assert!(rep[0].skipped_no_repo);
        assert!(!rep[0].committed);
        assert!(rep[0].error.is_none());
        assert!(!vault.join(".git").exists());

        // 2. Dépôt git initialisé : commit des nouveaux fichiers puis état propre.
        assert!(vk_agents::git::snapshot(&vault, "init").unwrap());
        std::fs::write(vault.join("b.md"), "# B\nNouvelle note.\n").unwrap();
        let rep_commit = e.backup(Some("main"), false).unwrap();
        assert_eq!(rep_commit.len(), 1);
        assert!(rep_commit[0].committed);
        assert_eq!(rep_commit[0].files, 1);
        assert!(!rep_commit[0].skipped_no_repo);
        assert_eq!(rep_commit[0].pushed, None);
        assert!(rep_commit[0].error.is_none());

        let rep_clean = e.backup(Some("main"), false).unwrap();
        assert!(!rep_clean[0].committed);
        assert_eq!(rep_clean[0].files, 0);
        assert!(rep_clean[0].error.is_none());
    }

    #[test]
    fn backup_reports_git_failure() {
        let d = tempfile::tempdir().unwrap();
        let (e, vault) = backup_engine(d.path(), false, false);
        // Un fichier `.git` corrompu fait échouer `git add -A`.
        std::fs::write(vault.join(".git"), "gitdir: /chemin/invalide/inexistant\n").unwrap();
        let rep = e.backup(Some("main"), false).unwrap();
        assert_eq!(rep.len(), 1);
        assert!(!rep[0].committed);
        assert!(!rep[0].skipped_no_repo);
        assert!(rep[0].error.is_some(), "une erreur git doit être remontée");
    }

    #[test]
    fn vk32_audit_persistence_error_logged_and_reported_without_erasing_git_error() {
        // Cas A : pas d'erreur git (pas d'origin), mais échec de persistance de l'audit réseau.
        let d = tempfile::tempdir().unwrap();
        let (e, vault) = backup_engine(d.path(), true, false);
        std::fs::write(vault.join("note.md"), "# Note\n").unwrap();
        assert!(vk_agents::git::snapshot(&vault, "init").unwrap());

        let rx = e.subscribe();
        let rep = e.backup_with_audit(Some("main"), true, |_| Err(VkError::Other("sqlite readonly".into()))).unwrap();
        assert_eq!(rep.len(), 1);
        assert_eq!(rep[0].pushed, Some(false));
        let err = rep[0].error.as_deref().expect("erreur d'audit attendue sur VaultBackup");
        assert!(err.contains("audit réseau non persisté") && err.contains("sqlite readonly"), "{err}");
        assert!(
            rx.try_iter().any(
                |ev| matches!(ev, Event::Log { level, message, .. } if level == "error" && message.contains("audit réseau non persisté"))
            ),
            "un log de niveau error doit être émis"
        );

        // Cas B : erreur git/sensibilité préexistante + échec d'audit -> les DEUX sont conservées.
        let d2 = tempfile::tempdir().unwrap();
        let (e2, vault2) = backup_engine(d2.path(), true, true);
        std::fs::write(vault2.join("secret.md"), "# Secret\n").unwrap();
        assert!(vk_agents::git::snapshot(&vault2, "init").unwrap());

        let rx2 = e2.subscribe();
        let rep2 = e2.backup_with_audit(Some("main"), true, |_| Err(VkError::Other("disque plein".into()))).unwrap();
        let err2 = rep2[0].error.as_deref().expect("erreurs attendues");
        assert!(err2.contains("sauvegarde distante refusée"), "l'erreur git/sensibilité ne doit pas être effacée : {err2}");
        assert!(err2.contains("audit réseau non persisté") && err2.contains("disque plein"), "{err2}");
        assert!(rx2.try_iter().any(|ev| matches!(ev, Event::Log { level, .. } if level == "error")));
    }
}
