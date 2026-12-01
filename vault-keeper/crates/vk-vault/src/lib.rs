//! **SEUL** crate autorisé à écrire dans un coffre Obsidian.
//!
//! Invariants (testés dans `tests/security.rs`) :
//! 1. *Jail* : tout chemin est relatif, lexicalement sûr, puis canonicalisé et
//!    doit rester sous la racine du coffre. Liens symboliques sortants, `..`,
//!    chemins absolus, noms réservés Windows : refusés.
//! 2. Dossiers de premier niveau limités à la liste autorisée du profil.
//! 3. Écriture atomique (temp + rename), verrou exclusif par coffre.
//! 4. Contrôle d'empreinte : si un fichier a changé depuis la planification → `Conflict`.
//! 5. Jamais de suppression ni de réécriture d'une note existante (on ajoute) ;
//!    notes `vk_lock: true` intouchables.
//! 6. Chaque op appliquée produit une `UndoEntry` (état avant) → annulation.

// Exception de frontière : ce crate est propriétaire des écritures de coffre.
#![allow(clippy::disallowed_methods)]

pub mod render;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use vk_types::{distill::is_safe_relative, OpPreview, VkError, VkResult, WriteOp, WritePlan};

pub fn sha256_hex(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

/// Verrou exclusif inter-processus maintenu par le noyau jusqu'au `Drop` (ou fin du process).
#[derive(Debug)]
pub struct FileLock(#[allow(dead_code)] File);

fn open_lock(path: &Path) -> VkResult<File> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| VkError::Other(format!("verrou {}: {e}", parent.display())))?;
    }
    OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
        .map_err(|e| VkError::Other(format!("verrou {}: {e}", path.display())))
}

/// Tente d'acquérir un verrou exclusif non bloquant sur `path`.
/// Renvoie `Ok(None)` si un autre descripteur vivant détient déjà le verrou.
pub fn try_lock_exclusive(path: &Path) -> VkResult<Option<FileLock>> {
    let f = open_lock(path)?;
    match f.try_lock() {
        Ok(()) => Ok(Some(FileLock(f))),
        Err(fs::TryLockError::WouldBlock) => Ok(None),
        Err(fs::TryLockError::Error(e)) => Err(VkError::Other(format!("verrou {}: {e}", path.display()))),
    }
}

pub fn lock_shared(path: &Path) -> VkResult<FileLock> {
    let f = open_lock(path)?;
    f.lock_shared().map_err(|e| VkError::Other(format!("verrou {}: {e}", path.display())))?;
    Ok(FileLock(f))
}

pub fn lock_exclusive(path: &Path) -> VkResult<FileLock> {
    let f = open_lock(path)?;
    f.lock().map_err(|e| VkError::Other(format!("verrou {}: {e}", path.display())))?;
    Ok(FileLock(f))
}
/// Indique si `path` est actuellement verrouillé par un processus actif.
pub fn is_file_locked(path: &Path) -> bool {
    if !path.exists() {
        return false;
    }
    matches!(try_lock_exclusive(path), Ok(None))
}

/// État avant/après d'une op appliquée, stocké par `vk-queue` pour l'annulation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UndoEntry {
    pub vault: String,
    /// Chemin relatif final.
    pub path: String,
    /// Contenu avant (None = le fichier n'existait pas).
    pub before: Option<String>,
    /// Empreinte du contenu écrit (pour détecter une modif externe avant annulation).
    pub after_sha: String,
    /// Pour un déplacement : chemin d'origine.
    #[serde(default)]
    pub moved_from: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ApplyReport {
    pub written: Vec<String>,
    pub skipped: Vec<(String, String)>,
    pub undo: Vec<UndoEntry>,
}

#[derive(Debug, Clone, Default)]
pub struct NoteScan {
    pub notes: Vec<String>,
    pub errors: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Vault {
    pub id: String,
    root: PathBuf,
    allowed: Vec<String>,
    pub inbox_dir: String,
    pub archive_dir: String,
    lock_path: PathBuf,
}

const WIN_RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9", "LPT1", "LPT2", "LPT3", "LPT4",
    "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Vérification lexicale d'un segment de chemin (portable mac/win/linux).
fn segment_ok(seg: &str) -> bool {
    if seg.is_empty() || seg == "." || seg == ".." || seg.len() > 200 {
        return false;
    }
    if seg.ends_with('.') || seg.ends_with(' ') {
        return false;
    }
    if seg.chars().any(|c| c.is_control() || "<>:\"|?*".contains(c)) {
        return false;
    }
    let stem = seg.split('.').next().unwrap_or("").to_ascii_uppercase();
    !WIN_RESERVED.contains(&stem.as_str())
}

/// chemin → (avant, après, déplacé depuis)
type SimState = BTreeMap<String, (Option<String>, String, Option<String>)>;

/// `canonicalize` sans le préfixe verbatim `\\?\` de Windows (sous lequel `/`
/// n'est plus un séparateur) quand le chemin a une forme classique `C:\…`.
pub fn canonicalize(p: &Path) -> std::io::Result<PathBuf> {
    let c = fs::canonicalize(p)?;
    #[cfg(windows)]
    {
        let s = c.to_string_lossy();
        if let Some(rest) = s.strip_prefix(r"\\?\") {
            let b = rest.as_bytes();
            if b.len() >= 3 && b[1] == b':' && b[2] == b'\\' && rest.len() < 260 {
                return Ok(PathBuf::from(rest));
            }
        }
    }
    Ok(c)
}

static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

impl Vault {
    /// `lock_dir` : dossier de données de l'app (le verrou ne pollue pas le coffre).
    pub fn open(
        id: &str,
        root: &Path,
        allowed_folders: Vec<String>,
        inbox_dir: &str,
        archive_dir: &str,
        lock_dir: &Path,
    ) -> VkResult<Self> {
        let root = canonicalize(root).map_err(|e| VkError::Config(format!("coffre {id} introuvable ({}): {e}", root.display())))?;
        if !root.is_dir() {
            return Err(VkError::Config(format!("coffre {id} : {} n'est pas un dossier", root.display())));
        }
        fs::create_dir_all(lock_dir).map_err(|e| VkError::Other(e.to_string()))?;
        Ok(Self {
            id: id.into(),
            root,
            allowed: allowed_folders,
            inbox_dir: inbox_dir.into(),
            archive_dir: archive_dir.into(),
            lock_path: lock_dir.join(format!("vault-{id}.lock")),
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn allowed_folders(&self) -> &[String] {
        &self.allowed
    }

    /// Le dossier de premier niveau est-il autorisé ?
    pub fn folder_allowed(&self, rel: &str) -> bool {
        let top = rel.split(['/', '\\']).next().unwrap_or("");
        self.allowed.iter().any(|f| f == top) || top == self.inbox_dir
    }

    /// Normalise un chemin de note (`.md` ajouté si absent, séparateurs `/`).
    pub fn note_rel(rel: &str) -> String {
        let r = rel.trim().replace('\\', "/");
        // On ne retire PAS un `/` initial : un chemin absolu doit être refusé par le jail.
        let r = r.trim_end_matches('/');
        if r.to_ascii_lowercase().ends_with(".md") {
            r.to_string()
        } else {
            format!("{r}.md")
        }
    }

    /// **Jail** : résout un chemin relatif en chemin absolu garanti sous la racine.
    pub fn jail(&self, rel: &str) -> VkResult<PathBuf> {
        let deny = |why: &str| Err(VkError::Jail(format!("{rel} ({why})")));
        if !is_safe_relative(rel) {
            return deny("chemin non relatif ou traversée");
        }
        let norm = rel.replace('\\', "/");
        for seg in norm.split('/') {
            if !segment_ok(seg) {
                return deny("segment invalide ou réservé");
            }
        }
        // Segment par segment : jamais de `/` littéral dans un PathBuf (Windows).
        let mut candidate = self.root.clone();
        for seg in norm.split('/') {
            candidate.push(seg);
        }
        if candidate.components().any(|c| matches!(c, Component::ParentDir)) {
            return deny("..");
        }
        // Le fichier final ne doit pas être un lien symbolique.
        if let Ok(md) = fs::symlink_metadata(&candidate) {
            if md.file_type().is_symlink() {
                return deny("lien symbolique");
            }
        }
        // Canonicaliser l'ancêtre existant le plus proche (résout les liens des dossiers).
        let mut anc = candidate.parent().map(Path::to_path_buf).unwrap_or_else(|| self.root.clone());
        let mut rest: Vec<std::ffi::OsString> = vec![];
        while !anc.exists() {
            match (anc.file_name(), anc.parent()) {
                (Some(n), Some(p)) => {
                    rest.push(n.to_os_string());
                    anc = p.to_path_buf();
                }
                _ => return deny("ancêtre introuvable"),
            }
        }
        let canon = canonicalize(&anc).map_err(|e| VkError::Jail(format!("{rel}: {e}")))?;
        if !canon.starts_with(&self.root) {
            return deny("sort du coffre (lien symbolique ?)");
        }
        let mut out = canon;
        for n in rest.iter().rev() {
            out.push(n);
        }
        out.push(candidate.file_name().ok_or_else(|| VkError::Jail(rel.into()))?);
        Ok(out)
    }

    pub fn read_bytes(&self, rel: &str) -> VkResult<Option<Vec<u8>>> {
        let p = self.jail(rel)?;
        match fs::read(&p) {
            Ok(b) => Ok(Some(b)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(VkError::Other(format!("{rel}: {e}"))),
        }
    }

    pub fn read_utf8_strict(&self, rel: &str) -> VkResult<Option<String>> {
        match self.read_bytes(rel)? {
            Some(b) => String::from_utf8(b).map(Some).map_err(|_| VkError::InvalidOutput(format!("{rel} : encodage non UTF-8"))),
            None => Ok(None),
        }
    }

    pub fn read(&self, rel: &str) -> VkResult<Option<String>> {
        Ok(self.read_bytes(rel)?.map(|b| String::from_utf8_lossy(&b).into_owned()))
    }

    pub fn exists(&self, rel: &str) -> bool {
        self.jail(rel).map(|p| p.exists()).unwrap_or(false)
    }

    /// Empreinte actuelle d'un fichier (None s'il n'existe pas).
    pub fn fingerprint(&self, rel: &str) -> VkResult<Option<String>> {
        Ok(self.read_bytes(rel)?.map(|b| sha256_hex(&b)))
    }

    /// Verrou exclusif du coffre (utile pour sérialiser `git` avec les écritures atomiques).
    pub fn lock_guard(&self) -> VkResult<File> {
        self.lock()
    }

    fn lock(&self) -> VkResult<File> {
        let f = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&self.lock_path)
            .map_err(|e| VkError::Other(format!("verrou: {e}")))?;
        f.lock().map_err(|e| VkError::Other(format!("verrou: {e}")))?;
        Ok(f)
    }

    fn atomic_write(&self, abs: &Path, content: &[u8]) -> VkResult<()> {
        let dir = abs.parent().ok_or_else(|| VkError::Jail(abs.display().to_string()))?;
        fs::create_dir_all(dir).map_err(|e| VkError::Other(e.to_string()))?;
        let n = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let tmp = dir.join(format!(".vk-{}-{n}.tmp", std::process::id()));
        let write = || -> VkResult<()> {
            let mut f = OpenOptions::new().write(true).create_new(true).open(&tmp).map_err(|e| VkError::Other(e.to_string()))?;
            f.write_all(content).map_err(|e| VkError::Other(e.to_string()))?;
            f.sync_all().map_err(|e| VkError::Other(e.to_string()))?;
            drop(f);
            fs::rename(&tmp, abs).map_err(|e| VkError::Other(e.to_string()))
        };
        if let Err(e) = write() {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }
        Ok(())
    }

    /// Archive le fichier brut, **immuable** : `archive_dir/AAAA/MM/<sha8>-<nom>`.
    /// Si l'archive existe déjà avec le même contenu (SHA-256 identique), la réutilise ;
    /// en cas de collision ou fichier modifié, alloue un chemin disambigué sans écraser.
    pub fn archive_raw(&self, bytes: &[u8], name: &str, date_ym: (&str, &str)) -> VkResult<String> {
        let sha = sha256_hex(bytes);
        let safe = render::slugify(name, 100);
        let dir = format!("{}/{}/{}", self.archive_dir, date_ym.0, date_ym.1);
        let _g = self.lock()?;
        for attempt in 0u32.. {
            let rel = match attempt {
                0 => format!("{dir}/{}-{safe}", &sha[..8]),
                1 => format!("{dir}/{sha}-{safe}"),
                n => format!("{dir}/{sha}-{n}-{safe}"),
            };
            let abs = self.jail(&rel)?;
            match fs::read(&abs) {
                Ok(existing) => {
                    if sha256_hex(&existing) == sha {
                        return Ok(rel);
                    }
                    continue;
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    self.atomic_write(&abs, bytes)?;
                    return Ok(rel);
                }
                Err(_) if abs.is_dir() => continue,
                Err(e) => return Err(VkError::Other(format!("{rel}: {e}"))),
            }
        }
        Err(VkError::Other("impossible d'allouer un chemin d'archive".into()))
    }

    /// « Purger » : supprime l'archive brute d'un job. **Seule suppression hors
    /// annulation** : le chemin doit être sous `archive_dir`, jailé, non symlink,
    /// un fichier régulier, et son contenu doit avoir l'empreinte `expected_sha`
    /// (sinon `Conflict` : ce n'est plus l'archive du job, on n'y touche pas).
    /// `Ok(false)` si le fichier n'existe plus.
    pub fn purge_raw_archive(&self, rel: &str, expected_sha: &str) -> VkResult<bool> {
        let norm = rel.replace('\\', "/");
        let prefix = format!("{}/", self.archive_dir.trim_end_matches('/'));
        if !norm.starts_with(&prefix) {
            return Err(VkError::Jail(format!("{rel} (hors du dossier d'archive)")));
        }
        let _g = self.lock()?;
        let abs = self.jail(&norm)?;
        let md = match fs::symlink_metadata(&abs) {
            Ok(m) => m,
            Err(_) => return Ok(false),
        };
        if !md.file_type().is_file() {
            return Err(VkError::Jail(format!("{rel} (pas un fichier régulier)")));
        }
        let bytes = fs::read(&abs).map_err(|e| VkError::Other(e.to_string()))?;
        if !sha256_hex(&bytes).eq_ignore_ascii_case(expected_sha) {
            return Err(VkError::Conflict(norm));
        }
        fs::remove_file(&abs).map_err(|e| VkError::Other(e.to_string()))?;
        Ok(true)
    }

    /// Calcule le résultat de chaque op **sans écrire** (aperçu de revue),
    /// en enchaînant les ops sur un même fichier.
    pub fn preview(&self, plan: &WritePlan, today: &str) -> VkResult<Vec<OpPreview>> {
        let (_, previews) = self.simulate(plan, today)?;
        Ok(previews)
    }

    fn simulate(&self, plan: &WritePlan, today: &str) -> VkResult<(SimState, Vec<OpPreview>)> {
        let mut state: SimState = BTreeMap::new();
        let mut created_here: Vec<String> = vec![];
        let mut previews = vec![];
        for op in &plan.ops {
            let target = match op {
                WriteOp::AddLink { from, .. } => Self::note_rel(from),
                WriteOp::MoveToInbox { .. } => op.target().replace('\\', "/"),
                _ => Self::note_rel(op.target()),
            };
            self.jail(&target)?;
            if !matches!(op, WriteOp::MoveToInbox { .. }) && !self.folder_allowed(&target) {
                return Err(VkError::FolderNotAllowed(target));
            }
            let current: Option<String> = match state.get(&target) {
                Some((_, after, _)) => Some(after.clone()),
                None => self.read_utf8_strict(&target)?,
            };
            if let Some(c) = &current {
                if render::is_locked(c) {
                    return Err(VkError::Locked(target));
                }
            }
            let before_for_preview = current.clone();
            let new: Option<String> = match op {
                WriteOp::CreateNote { frontmatter, body, .. } => match &current {
                    // Existe déjà (et pas créée par ce plan) : on ajoute une section, jamais d'écrasement.
                    Some(c) if !created_here.contains(&target) => render::append_section(c, &format!("Ajout du {today}"), body, today),
                    Some(_) => return Err(VkError::Other(format!("{target} créée deux fois dans le même plan"))),
                    None => {
                        created_here.push(target.clone());
                        Some(render::create_note(frontmatter, body))
                    }
                },
                WriteOp::AppendSection { heading, body, .. } => {
                    let c = current.clone().ok_or_else(|| VkError::Other(format!("{target} n'existe pas")))?;
                    render::append_section(&c, heading, body, today)
                }
                WriteOp::AppendBullet { section, bullet, .. } => {
                    let c = current.clone().ok_or_else(|| VkError::Other(format!("{target} n'existe pas")))?;
                    render::append_bullet(&c, section, bullet, today)
                }
                WriteOp::AddLink { to, label, .. } => {
                    let c = current.clone().ok_or_else(|| VkError::Other(format!("{target} n'existe pas")))?;
                    render::add_link(&c, to, label)
                }
                WriteOp::MoveToInbox { reason, .. } => {
                    let c = current.clone().ok_or_else(|| VkError::Other(format!("{target} n'existe pas")))?;
                    let name = Path::new(&target).file_name().and_then(|n| n.to_str()).unwrap_or("note.md").to_string();
                    let mut dest = format!("{}/{name}", self.inbox_dir);
                    let mut i = 1;
                    while self.exists(&dest) || state.contains_key(&dest) {
                        dest = format!("{}/{}-{i}.md", self.inbox_dir, name.trim_end_matches(".md"));
                        i += 1;
                    }
                    self.jail(&dest)?;
                    previews.push(OpPreview {
                        op: format!("move_to_inbox ({reason})"),
                        path: dest.clone(),
                        before: None,
                        after: c.clone(),
                    });
                    state.insert(dest, (None, c, Some(target.clone())));
                    continue;
                }
            };
            match new {
                Some(after) => {
                    previews.push(OpPreview {
                        op: op.name().into(),
                        path: target.clone(),
                        before: before_for_preview,
                        after: after.clone(),
                    });
                    let orig_before = state.get(&target).map(|s| s.0.clone()).unwrap_or(current);
                    state.insert(target, (orig_before, after, None));
                }
                None => previews.push(OpPreview {
                    op: format!("{} (doublon, ignoré)", op.name()),
                    path: target,
                    before: before_for_preview.clone(),
                    after: before_for_preview.unwrap_or_default(),
                }),
            }
        }
        Ok((state, previews))
    }

    /// Applique un plan : vérification complète **avant** toute écriture, puis
    /// écritures atomiques sous verrou ; en cas d'échec au milieu, les fichiers
    /// déjà écrits sont restaurés.
    pub fn apply(&self, plan: &WritePlan, today: &str) -> VkResult<ApplyReport> {
        self.apply_with_intent(plan, today, |_| Ok(()))
    }

    /// Le journal d'intention doit être durable avant la première écriture. Il est construit
    /// sous le même verrou que la simulation et les écritures.
    pub fn apply_with_intent(
        &self,
        plan: &WritePlan,
        today: &str,
        persist: impl FnOnce(&ApplyReport) -> VkResult<()>,
    ) -> VkResult<ApplyReport> {
        if plan.vault != self.id {
            return Err(VkError::Other(format!("plan pour {} appliqué à {}", plan.vault, self.id)));
        }
        let _g = self.lock()?;
        // Contrôle d'empreinte (Obsidian / synchro a-t-il modifié un fichier ?).
        for (path, expected) in &plan.base {
            let now = self.fingerprint(path)?;
            if &now != expected {
                return Err(VkError::Conflict(path.clone()));
            }
        }
        let (state, _) = self.simulate(plan, today)?;
        let mut report = ApplyReport::default();
        for (path, (before, after, moved_from)) in &state {
            if before.as_deref() == Some(after.as_str()) && moved_from.is_none() {
                continue;
            }
            report.written.push(path.clone());
            report.undo.push(UndoEntry {
                vault: self.id.clone(),
                path: path.clone(),
                before: before.clone(),
                after_sha: sha256_hex(after.as_bytes()),
                moved_from: moved_from.clone(),
            });
        }
        let mut moved_sources = std::collections::BTreeSet::new();
        for src in report.undo.iter().filter_map(|entry| entry.moved_from.as_ref()) {
            if state.contains_key(src) || !moved_sources.insert(src) {
                return Err(VkError::Conflict(src.clone()));
            }
        }
        persist(&report)?;
        let result = (|| {
            for entry in &report.undo {
                if self.fingerprint(&entry.path)? != entry.before.as_ref().map(|s| sha256_hex(s.as_bytes())) {
                    return Err(VkError::Conflict(entry.path.clone()));
                }
                let abs = self.jail(&entry.path)?;
                self.atomic_write(&abs, state[&entry.path].1.as_bytes())?;
            }
            // Déplacements : supprimer la source seulement une fois la copie écrite.
            for entry in &report.undo {
                if let Some(src) = &entry.moved_from {
                    if self.fingerprint(src)?.as_deref() != Some(entry.after_sha.as_str()) {
                        return Err(VkError::Conflict(src.clone()));
                    }
                    fs::remove_file(self.jail(src)?).map_err(|e| VkError::Other(format!("{src}: {e}")))?;
                }
            }
            Ok(())
        })();
        if let Err(e) = result {
            self.rollback_intent_unlocked(&report.undo)?;
            return Err(e);
        }
        Ok(report)
    }

    /// Restaure une écriture interrompue sans écraser de modifications externes.
    /// La reprise peut être interrompue à son tour et relancée.
    pub fn rollback_intent(&self, report: &ApplyReport) -> VkResult<()> {
        let _g = self.lock()?;
        self.rollback_intent_unlocked(&report.undo)
    }

    fn rollback_intent_unlocked(&self, undo: &[UndoEntry]) -> VkResult<()> {
        let mut applied = Vec::new();
        // Vérifie tout avant de restaurer quoi que ce soit.
        for entry in undo.iter().rev() {
            if entry.vault != self.id {
                return Err(VkError::Other("journal d'un autre coffre".into()));
            }
            let current = self.fingerprint(&entry.path)?;
            let before = entry.before.as_ref().map(|s| sha256_hex(s.as_bytes()));
            let written = current.as_deref() == Some(entry.after_sha.as_str());
            if !written && current != before {
                return Err(VkError::Conflict(entry.path.clone()));
            }
            let mut restore_source = false;
            if let Some(src) = &entry.moved_from {
                match self.fingerprint(src)?.as_deref() {
                    Some(sha) if sha == entry.after_sha => {}
                    None if written => restore_source = true,
                    _ => return Err(VkError::Conflict(src.clone())),
                }
            }
            if written {
                applied.push((entry, restore_source));
            }
        }
        for (entry, restore_source) in applied {
            let path = self.jail(&entry.path)?;
            if self.fingerprint(&entry.path)?.as_deref() != Some(entry.after_sha.as_str()) {
                return Err(VkError::Conflict(entry.path.clone()));
            }
            if let Some(src) = &entry.moved_from {
                if restore_source {
                    if self.fingerprint(src)?.is_some() {
                        return Err(VkError::Conflict(src.clone()));
                    }
                    let bytes = fs::read(&path).map_err(|e| VkError::Other(e.to_string()))?;
                    self.atomic_write(&self.jail(src)?, &bytes)?;
                } else if self.fingerprint(src)?.as_deref() != Some(entry.after_sha.as_str()) {
                    return Err(VkError::Conflict(src.clone()));
                }
            }
            match &entry.before {
                Some(before) => self.atomic_write(&path, before.as_bytes())?,
                None => fs::remove_file(&path).map_err(|e| VkError::Other(e.to_string()))?,
            }
        }
        Ok(())
    }

    /// Annule une op appliquée. Refuse (`Conflict`) si le fichier a été modifié depuis.
    pub fn revert(&self, u: &UndoEntry) -> VkResult<()> {
        let _g = self.lock()?;
        self.revert_unlocked(u)
    }

    /// Annule une op appliquée de manière idempotente : si le disque est déjà dans
    /// l'état restauré, renvoie `Ok(())` ; sinon délègue à `revert_unlocked` (qui
    /// refuse `Conflict` en cas de modification externe).
    pub fn revert_reconciling(&self, u: &UndoEntry) -> VkResult<()> {
        if u.vault != self.id {
            return Err(VkError::Other("mauvais coffre".into()));
        }
        let _g = self.lock()?;
        let abs = self.jail(&u.path)?;
        let dst = match fs::read(&abs) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(VkError::Other(format!("{}: {e}", u.path))),
        };
        if let Some(src) = &u.moved_from {
            if dst.is_none() {
                let src_abs = self.jail(src)?;
                match fs::read(&src_abs) {
                    Ok(bytes) if sha256_hex(&bytes) == u.after_sha => return Ok(()),
                    Ok(_) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => return Err(VkError::Other(format!("{src}: {e}"))),
                }
            }
        } else {
            match (&u.before, &dst) {
                (None, None) => return Ok(()),
                (Some(b), Some(bytes)) if bytes.as_slice() == b.as_bytes() => return Ok(()),
                _ => {}
            }
        }
        self.revert_unlocked(u)
    }

    fn revert_unlocked(&self, u: &UndoEntry) -> VkResult<()> {
        if u.vault != self.id {
            return Err(VkError::Other("mauvais coffre".into()));
        }
        let abs = self.jail(&u.path)?;
        let current = match fs::read(&abs) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()), // déjà supprimé par l'utilisateur
            Err(e) => return Err(VkError::Other(format!("{}: {e}", u.path))),
        };
        if sha256_hex(&current) != u.after_sha {
            return Err(VkError::Conflict(u.path.clone()));
        }
        if let Some(src) = &u.moved_from {
            let src_abs = self.jail(src)?;
            match fs::read(&src_abs) {
                Ok(existing) => {
                    if sha256_hex(&existing) != u.after_sha {
                        return Err(VkError::Conflict(src.clone()));
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    self.atomic_write(&src_abs, &current)?;
                }
                Err(e) => return Err(VkError::Other(format!("{src}: {e}"))),
            }
            return match fs::remove_file(&abs) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(VkError::Other(format!("{}: {e}", u.path))),
            };
        }
        match &u.before {
            Some(b) => self.atomic_write(&abs, b.as_bytes()),
            // Fichier créé par l'app : l'annulation le retire (seule suppression autorisée).
            None => match fs::remove_file(&abs) {
                Ok(()) => Ok(()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                Err(e) => Err(VkError::Other(format!("{}: {e}", u.path))),
            },
        }
    }

    /// Met à jour `.obsidian/graph.json` sous verrou avec vérification d'empreinte
    /// optionnelle, lecture UTF-8 stricte, validation JSON et journal d'intention
    /// persisté **avant** l'écriture atomique (rollback en cas d'échec disque).
    pub fn update_graph_config_with_intent<T, P>(
        &self,
        expected_before_sha: Option<&str>,
        transform: T,
        persist: P,
    ) -> VkResult<Option<UndoEntry>>
    where
        T: FnOnce(Option<&str>) -> VkResult<String>,
        P: FnOnce(&ApplyReport) -> VkResult<()>,
    {
        let rel = ".obsidian/graph.json";
        let abs = self.jail(rel)?;
        let _g = self.lock()?;
        let before = self.read_utf8_strict(rel)?;
        if let Some(expected) = expected_before_sha {
            let actual = before.as_deref().map(|s| sha256_hex(s.as_bytes()));
            if actual.as_deref() != Some(expected) {
                return Err(VkError::Conflict(rel.into()));
            }
        }
        let after = transform(before.as_deref())?;
        serde_json::from_str::<serde_json::Value>(&after).map_err(|e| VkError::InvalidOutput(format!("graph.json : {e}")))?;
        if before.as_deref() == Some(after.as_str()) {
            return Ok(None);
        }
        let entry =
            UndoEntry { vault: self.id.clone(), path: rel.into(), before, after_sha: sha256_hex(after.as_bytes()), moved_from: None };
        let report = ApplyReport { written: vec![rel.into()], skipped: vec![], undo: vec![entry.clone()] };
        persist(&report)?;
        if let Err(e) = self.atomic_write(&abs, after.as_bytes()) {
            self.rollback_intent_unlocked(&report.undo)?;
            return Err(e);
        }
        Ok(Some(entry))
    }

    /// Écrit `.obsidian/graph.json` (couleurs du graphe). Seul fichier hors
    /// note que l'app touche ; contenu JSON validé ; annulable.
    pub fn write_graph_config(&self, json: &str) -> VkResult<Option<UndoEntry>> {
        serde_json::from_str::<serde_json::Value>(json).map_err(|e| VkError::InvalidOutput(format!("graph.json : {e}")))?;
        self.update_graph_config_with_intent(None, |_| Ok(json.to_string()), |_| Ok(()))
    }

    fn display_rel(&self, p: &Path) -> String {
        p.strip_prefix(&self.root)
            .ok()
            .filter(|r| !r.as_os_str().is_empty())
            .map(|r| r.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|| ".".into())
    }

    /// Parcourt le coffre pour lister les notes `.md` (chemins relatifs sans extension,
    /// dossiers cachés et symlinks exclus) tout en signalant les erreurs de parcours.
    pub fn scan_notes(&self) -> NoteScan {
        let mut notes = vec![];
        let mut errors = vec![];
        let mut stack = vec![self.root.clone()];
        while let Some(d) = stack.pop() {
            let rd = match fs::read_dir(&d) {
                Ok(rd) => rd,
                Err(e) => {
                    errors.push(format!("{}: {e}", self.display_rel(&d)));
                    continue;
                }
            };
            for entry in rd {
                let e = match entry {
                    Ok(e) => e,
                    Err(err) => {
                        errors.push(format!("{}: {err}", self.display_rel(&d)));
                        continue;
                    }
                };
                let name = e.file_name().to_string_lossy().into_owned();
                if name.starts_with('.') {
                    continue;
                }
                let p = e.path();
                let ft = match e.file_type() {
                    Ok(ft) => ft,
                    Err(err) => {
                        errors.push(format!("{}: {err}", self.display_rel(&p)));
                        continue;
                    }
                };
                if ft.is_symlink() {
                    continue; // ne jamais suivre un lien hors coffre
                }
                if ft.is_dir() {
                    stack.push(p);
                } else if name.ends_with(".md") {
                    if let Ok(rel) = p.strip_prefix(&self.root) {
                        let r = rel.to_string_lossy().replace('\\', "/");
                        notes.push(r.trim_end_matches(".md").to_string());
                    }
                }
            }
        }
        notes.sort();
        errors.sort();
        NoteScan { notes, errors }
    }

    /// Liste des notes `.md` (chemins relatifs sans extension), dossiers cachés exclus.
    pub fn iter_notes(&self) -> Vec<String> {
        self.scan_notes().notes
    }

    /// Parcourt les notes `.md` de manière déterministe et s'arrête dès que `max_entries`
    /// notes sont collectées (renvoie `truncated = true` si d'autres notes existent,
    /// sans parcourir le reste de l'arborescence).
    pub fn iter_notes_bounded(&self, max_entries: usize) -> (Vec<String>, bool) {
        enum Item {
            Dir(PathBuf),
            Note(String),
        }
        let mut out = Vec::with_capacity(max_entries.min(256));
        let mut stack = vec![Item::Dir(self.root.clone())];
        while let Some(item) = stack.pop() {
            match item {
                Item::Note(rel) => {
                    if out.len() >= max_entries {
                        return (out, true);
                    }
                    out.push(rel);
                }
                Item::Dir(d) => {
                    let Ok(rd) = fs::read_dir(&d) else { continue };
                    let mut children: Vec<(String, Item)> = vec![];
                    for e in rd.flatten() {
                        let name = e.file_name().to_string_lossy().into_owned();
                        if name.starts_with('.') {
                            continue;
                        }
                        let Ok(ft) = e.file_type() else { continue };
                        if ft.is_symlink() {
                            continue; // ne jamais suivre un lien hors coffre
                        }
                        let p = e.path();
                        if ft.is_dir() {
                            children.push((format!("{name}/"), Item::Dir(p)));
                        } else if name.ends_with(".md") {
                            if let Ok(rel) = p.strip_prefix(&self.root) {
                                let r = rel.to_string_lossy().replace('\\', "/");
                                let stem = name.trim_end_matches(".md").to_string();
                                children.push((stem, Item::Note(r.trim_end_matches(".md").to_string())));
                            }
                        }
                    }
                    children.sort_by(|a, b| a.0.cmp(&b.0));
                    for (_, child) in children.into_iter().rev() {
                        stack.push(child);
                    }
                }
            }
        }
        (out, false)
    }
}

#[cfg(test)]
mod tests;
