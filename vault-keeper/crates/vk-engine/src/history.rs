//! Historique : ce que les jobs ont réellement écrit (journal d'annulation de `vk-queue`),
//! diff d'un fichier écrit et lien `obsidian://`. Lecture seule ; aucune IO réseau / process ici :
//! l'ouverture du lien est faite par le shell applicatif (voir `app/src-tauri/AGENTS.md`).

use super::*;
use vk_vault::UndoEntry;

/// Jobs listés dans l'historique.
const HISTORY_STATES: [JobState; 3] = [JobState::Applied, JobState::Failed, JobState::Cancelled];

/// Encodage pourcentage strict : seuls `A-Z a-z 0-9 - _ . ~` restent tels quels (`/` → `%2F`).
pub fn percent_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// `obsidian://open?vault=<nom du dossier>&file=<chemin relatif sans .md>`.
/// `rel` est supposé déjà validé (chemin du journal d'un job).
pub fn obsidian_url(vault_name: &str, rel: &str) -> String {
    let rel = rel.replace('\\', "/");
    let file = match rel.strip_suffix(".md").or_else(|| rel.strip_suffix(".MD")) {
        Some(stem) => stem,
        None => rel.as_str(),
    };
    format!("obsidian://open?vault={}&file={}", percent_encode(vault_name), percent_encode(file))
}

fn kind_of(u: &UndoEntry) -> FileChangeKind {
    if u.moved_from.is_some() {
        FileChangeKind::Moved
    } else if u.before.is_none() {
        FileChangeKind::Created
    } else {
        FileChangeKind::Modified
    }
}

impl Engine {
    /// Nom du dossier du coffre tel qu'Obsidian le connaît (nom du répertoire racine).
    pub(crate) fn vault_folder_name(&self, vault: &str) -> Option<String> {
        let p = self.profile();
        let root = p.vault(vault)?.root();
        root.file_name().map(|n| n.to_string_lossy().into_owned())
    }

    /// Entrées du journal d'un job : (annulée, entrée). Seules ces entrées sont adressables.
    fn job_entries(&self, job: &str) -> VkResult<Vec<(bool, UndoEntry)>> {
        self.queue
            .undo_all_for_job(job)?
            .into_iter()
            .map(|(_, _, json, rev)| serde_json::from_str::<UndoEntry>(&json).map(|u| (rev, u)).map_err(|e| VkError::Other(e.to_string())))
            .collect()
    }

    fn entry_for(&self, job: &str, vault: Option<&str>, path: &str) -> VkResult<(bool, UndoEntry)> {
        let want = path.replace('\\', "/");
        self.job_entries(job)?
            .into_iter()
            .find(|(_, u)| u.path == want && vault.is_none_or(|v| u.vault == v))
            .ok_or_else(|| VkError::Other("fichier étranger à ce job".into()))
    }

    /// Jobs terminés (appliqués, échoués, annulés), plus récents d'abord, avec leurs fichiers écrits.
    pub fn history(&self, limit: usize) -> VkResult<Vec<HistoryEntry>> {
        let mut out = vec![];
        for j in self.queue.list_states(&HISTORY_STATES, limit)? {
            let mut files: Vec<HistoryFile> = vec![];
            for (reverted, u) in self.job_entries(&j.id)? {
                if files.iter().any(|f| f.vault == u.vault && f.path == u.path) {
                    continue;
                }
                let vault_name = self.vault_folder_name(&u.vault);
                files.push(HistoryFile { vault: u.vault.clone(), vault_name, path: u.path.clone(), kind: kind_of(&u), reverted });
            }
            out.push(HistoryEntry {
                job_id: j.id.clone(),
                source_name: j.source.name.clone(),
                state: j.state,
                updated_at: j.updated_at.clone(),
                vault_name: j.vault.as_deref().and_then(|v| self.vault_folder_name(v)),
                vault_id: j.vault.clone(),
                last_error: j.last_error.clone(),
                files,
            });
        }
        Ok(out)
    }

    /// Diff d'un fichier écrit par `job` (compatible sans coffre explicite).
    pub fn history_diff(&self, job: &str, path: &str) -> VkResult<HistoryDiff> {
        self.history_diff_in(job, None, path)
    }

    /// Diff d'un fichier écrit par `job` dans un coffre optionnellement précisé.
    /// `after` reflète l'état courant du coffre ; `changed_since` signale toute
    /// édition ou suppression ultérieure (empreinte calculée sur les octets bruts).
    pub fn history_diff_in(&self, job: &str, vault: Option<&str>, path: &str) -> VkResult<HistoryDiff> {
        let (_, u) = self.entry_for(job, vault, path)?;
        let v = self.open_vault(&u.vault)?;
        let after = v.read(&u.path)?;
        let current_sha = v.fingerprint(&u.path)?;
        let changed_since = current_sha.as_deref() != Some(u.after_sha.as_str());
        Ok(HistoryDiff { vault: u.vault.clone(), path: u.path.clone(), kind: kind_of(&u), before: u.before.clone(), after, changed_since })
    }

    /// URL `obsidian://` d'un fichier écrit par `job` (compatible sans coffre explicite).
    pub fn obsidian_url_for(&self, job: &str, path: &str) -> VkResult<String> {
        self.obsidian_url_for_in(job, None, path)
    }

    /// URL `obsidian://` d'un fichier écrit par `job` dans un coffre optionnellement précisé.
    pub fn obsidian_url_for_in(&self, job: &str, vault: Option<&str>, path: &str) -> VkResult<String> {
        let (_, u) = self.entry_for(job, vault, path)?;
        let name = self.vault_folder_name(&u.vault).ok_or_else(|| VkError::Config(format!("coffre inconnu : {}", u.vault)))?;
        Ok(obsidian_url(&name, &u.path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_encodes_special_characters() {
        assert_eq!(
            obsidian_url("Mon Coffre", "01-Cours/Théorie des groupes.md"),
            "obsidian://open?vault=Mon%20Coffre&file=01-Cours%2FTh%C3%A9orie%20des%20groupes"
        );
        assert_eq!(obsidian_url("V", "a/C# & ? =x.md"), "obsidian://open?vault=V&file=a%2FC%23%20%26%20%3F%20%3Dx");
        assert_eq!(obsidian_url("V", "deep/er/path/Note.MD"), "obsidian://open?vault=V&file=deep%2Fer%2Fpath%2FNote");
        // un seul `.md` final retiré ; le reste du nom est conservé
        assert_eq!(obsidian_url("V", "a.md.md"), "obsidian://open?vault=V&file=a.md");
        assert_eq!(obsidian_url("V", "a\\b.md"), "obsidian://open?vault=V&file=a%2Fb");
        assert!(obsidian_url("é&#", "x.md").starts_with("obsidian://open?vault=%C3%A9%26%23&"));
    }
}
