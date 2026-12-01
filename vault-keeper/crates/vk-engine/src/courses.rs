//! Synchro de cours (port de `hooks/watch_courses.py`) : routage miroir, étape `Plan` sans LLM
//! (`PipelineOutput::Cours`, constructeur `vk-plan::courses`) et scan à la demande (`vk sync`).

use crate::pipeline::Flow;
use crate::Engine;
use std::path::{Component, Path};
use vk_ingest::courses::{file_uri, nfc};
use vk_plan::courses::{build_course_plan_for_source, CourseInput};
use vk_route::RouteDecision;
use vk_types::{Job, JobState, SourceKind, VkError, VkResult};

/// Bilan d'un `vk sync`.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SyncReport {
    /// Fichiers éligibles (globs, hors fichiers cachés / `.icloud`).
    pub scanned: usize,
    /// Nouveaux jobs mis en file.
    pub enqueued: usize,
    /// Contenu déjà connu (déduplication par empreinte) : rien à refaire.
    pub unchanged: usize,
    pub failed: usize,
}

impl Engine {
    /// Routage **miroir** : dossier de la note = dossier du fichier source relatif à la racine du
    /// watcher (`mirror = true`). `None` si le job ne vient pas d'un tel watcher ; sinon une
    /// décision `Route`, ou `Inbox` si le dossier est vide / hors racine / non autorisé.
    pub(crate) fn mirror_decision(&self, job: &Job, vault_id: &str) -> Option<RouteDecision> {
        let SourceKind::Watcher { id } = &job.source.origin else { return None };
        let profile = self.profile();
        let w = profile.watcher(id).filter(|w| w.mirror)?;
        let inbox = |why: String| Some(RouteDecision::Inbox { vault: vault_id.into(), reason: why });
        let Some(dir) = job.source.path.as_deref().and_then(|p| vk_watch::mirror_dir(w, Path::new(p))) else {
            return inbox("miroir : fichier hors du dossier suivi".into());
        };
        let dir = nfc(&dir);
        if dir.is_empty() {
            return inbox("miroir : fichier à la racine du dossier suivi (pas de dossier de cours)".into());
        }
        match self.open_vault(vault_id) {
            Ok(v) if v.folder_allowed(&dir) => {
                Some(RouteDecision::Route { vault: vault_id.into(), note_type: None, folder: dir, rule: "watcher.mirror".into() })
            }
            Ok(_) => inbox(format!("miroir : dossier « {} » non autorisé dans le coffre", dir.split('/').next().unwrap_or(""))),
            Err(e) => inbox(format!("miroir : {e}")),
        }
    }

    /// Dossier miroir choisi par `Route` (décision `Route` du job), s'il y en a un.
    pub(crate) fn cours_folder(&self, job_id: &str) -> Option<String> {
        match self.queue.get_json::<RouteDecision>(job_id, "route").ok().flatten()? {
            RouteDecision::Route { folder, .. } => Some(folder),
            _ => None,
        }
    }

    /// Identité source stable (normalisée NFC) relative à la racine du watcher, ou
    /// `{folder}/{file_name}` pour un dépôt manuel (`VK-76`).
    fn cours_source_rel(&self, job: &Job, folder: &str) -> String {
        let from_watcher = if let (SourceKind::Watcher { id }, Some(src)) = (&job.source.origin, job.source.path.as_deref()) {
            let profile = self.profile();
            profile.watcher(id).and_then(|w| {
                let p = Path::new(src);
                let root = w.root();
                let rel = p.strip_prefix(&root).ok().map(Path::to_path_buf).or_else(|| {
                    let r = std::fs::canonicalize(&root).ok()?;
                    let cp = std::fs::canonicalize(p).ok()?;
                    cp.strip_prefix(&r).ok().map(Path::to_path_buf)
                })?;
                let parts: Vec<String> = rel
                    .components()
                    .map(|c| match c {
                        Component::Normal(n) => n.to_str().map(String::from),
                        _ => None,
                    })
                    .collect::<Option<_>>()?;
                (!parts.is_empty()).then(|| nfc(&parts.join("/")))
            })
        } else {
            None
        };
        from_watcher.unwrap_or_else(|| {
            let f = nfc(folder.trim().replace('\\', "/").trim_matches('/'));
            let name = nfc(job.source.name.trim().replace('\\', "/").trim_matches('/'));
            if f.is_empty() {
                name
            } else {
                format!("{f}/{name}")
            }
        })
    }

    /// Étape `Plan` d'un pipeline `output = "cours"` : fiche support + MOC, sans LLM.
    pub(crate) fn stage_plan_cours(&self, job: &Job) -> VkResult<Flow> {
        let id = &job.id;
        let folder = self.cours_folder(id).ok_or_else(|| VkError::Other("dossier miroir manquant".into()))?;
        let vault = self.open_vault(job.vault.as_deref().unwrap_or_default())?;
        let archive: String = self.queue.get_json(id, "archive")?.unwrap_or_default();
        let (_, text): (String, String) = self.queue.get_json(id, "redacted")?.unwrap_or_default();
        let src = job.source.path.clone().unwrap_or_default();
        let name = &job.source.name;
        let ext = Path::new(name).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        let source_rel = self.cours_source_rel(job, &folder);
        let uri = file_uri(&src);
        let built = build_course_plan_for_source(
            &CourseInput {
                job_id: id,
                vault: &vault,
                folder: &folder,
                file_name: name,
                file_uri: &uri,
                archive: &archive,
                text: &text,
                is_pdf: ext == "pdf",
                ambiguous_stem: false,
            },
            &source_rel,
        )?;
        let Some(cp) = built else { return Ok(Flow::Stop(JobState::Skipped, Some("document vide".into()))) };
        for p in &cp.skipped_locked {
            self.hub.log("info", format!("{p} : note verrouillée (vk_lock / kb_lock), opération sautée"));
        }
        self.queue.put_json(id, "plan", &cp.plan)?;
        Ok(Flow::Next)
    }

    /// `vk sync <watcher>` : met en file tous les fichiers éligibles sous la racine du watcher
    /// (globs `include` / `exclude`, hors cachés et `.icloud`). La file déduplique par empreinte :
    /// un fichier inchangé n'est pas remis en file.
    pub fn sync_watcher(&self, watcher_id: &str) -> VkResult<SyncReport> {
        let profile = self.profile();
        let w = profile.watcher(watcher_id).ok_or_else(|| VkError::Config(format!("watcher inconnu : {watcher_id}")))?;
        if !w.root().is_dir() {
            return Err(VkError::Config(format!("watcher {watcher_id} : {} n'est pas un dossier", w.root().display())));
        }
        let mut rep = SyncReport::default();
        for p in vk_watch::initial_scan(w, usize::MAX) {
            rep.scanned += 1;
            match self.submit_file(&p, SourceKind::Watcher { id: w.id.clone() }, None) {
                Ok((_, true)) => rep.enqueued += 1,
                Ok((_, false)) => rep.unchanged += 1,
                Err(e) => {
                    rep.failed += 1;
                    self.hub.log("warn", format!("{} : {e}", p.display()));
                }
            }
        }
        Ok(rep)
    }
}
