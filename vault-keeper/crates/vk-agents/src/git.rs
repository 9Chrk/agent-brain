//! Snapshot `git` local d'un coffre avant un lot d'écritures (option
//! `git_snapshot = true`). **Jamais** de `push`, `fetch`, `remote` : aucun réseau.

use crate::{run_sandboxed, which, RunSpec};
use std::path::Path;
use std::time::Duration;
use vk_types::provider::CancelToken;
use vk_types::{VkError, VkResult};

fn git(root: &Path, args: &[&str]) -> VkResult<crate::RunOutput> {
    let bin = which("git").ok_or_else(|| VkError::Other("git introuvable".into()))?;
    // Défense : sous-commandes réseau interdites.
    if args.iter().any(|a| matches!(*a, "push" | "fetch" | "pull" | "clone" | "remote" | "submodule")) {
        return Err(VkError::Egress("commande git réseau interdite".into()));
    }
    run_sandboxed(
        RunSpec {
            program: &bin,
            args: args.iter().map(|s| s.to_string()).collect(),
            stdin: None,
            extra_env: &[],
            timeout: Duration::from_secs(120),
            cwd: Some(root),
        },
        &CancelToken::new(),
    )
}

/// Initialise si besoin puis commit tout l'état courant. Renvoie `true` si un commit a été créé.
pub fn snapshot(root: &Path, message: &str) -> VkResult<bool> {
    if !root.join(".git").exists() {
        git(root, &["init", "-q"])?;
    }
    git(root, &["add", "-A"])?;
    let st = git(root, &["status", "--porcelain"])?;
    if st.stdout.trim().is_empty() {
        return Ok(false);
    }
    let out = git(
        root,
        &[
            "-c",
            "user.name=Vault Keeper",
            "-c",
            "user.email=vault-keeper@localhost",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-q",
            "-m",
            message,
        ],
    )?;
    if out.status != Some(0) {
        return Err(VkError::Other(format!("git commit : {}", out.stderr.chars().take(200).collect::<String>())));
    }
    Ok(true)
}
