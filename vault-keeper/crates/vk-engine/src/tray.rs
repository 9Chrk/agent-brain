//! Résumé pour le tray de la barre de menus (Lot E2) : logique **pure et testable**.
//! Le shell Tauri (`app/src-tauri/src/tray.rs`) ne fait que dessiner ce résumé.
//! Lecture seule : aucune écriture, aucun appel LLM.

use crate::{today, Engine};
use vk_types::system::{Regime, ThermalMode};
use vk_types::{JobState, PauseScope, Stage, VkResult};

/// Nombre maximal de jobs listés dans le menu (les autres sont résumés « … et N autres »).
pub const MAX_LISTED_JOBS: usize = 5;

/// Glyphes de l'animation discrète (titre uniquement), utilisés seulement si des jobs sont actifs.
pub const FRAMES: [&str; 4] = ["⟡", "◇", "⟡", "◆"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayJob {
    pub id: String,
    pub title: String,
    /// Étape en français (`stage_label`).
    pub stage: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayProvider {
    pub id: String,
    /// Pause demandée par l'utilisateur.
    pub paused: bool,
    /// Pause thermique en mémoire (LLM local) : affichée, non modifiable.
    pub thermal_paused: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayResult {
    pub title: String,
    /// Libellé français : « terminé », « à revoir », « échec ».
    pub state: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TraySummary {
    /// Jobs en cours (en file ou en traitement), plus récents d'abord, limités à `MAX_LISTED_JOBS`.
    pub active: Vec<TrayJob>,
    /// Nombre total de jobs actifs (peut dépasser `active.len()`).
    pub active_total: usize,
    /// Jobs en attente de validation humaine (`NeedsReview`).
    pub needs_review: usize,
    /// Tokens consommés aujourd'hui, tous fournisseurs confondus.
    pub tokens_today: u64,
    pub mode: ThermalMode,
    pub regime: Regime,
    pub global_paused: bool,
    pub providers: Vec<TrayProvider>,
    pub last_result: Option<TrayResult>,
}

/// Titre de la barre de menus : « ⟡ » au repos, « <glyphe> N » avec N jobs actifs.
/// L'animation (`frame`) n'agit que si `active > 0`.
pub fn tray_title(active: usize, frame: usize) -> String {
    if active == 0 {
        FRAMES[0].to_string()
    } else {
        format!("{} {active}", FRAMES[frame % FRAMES.len()])
    }
}

pub fn stage_label(s: Stage) -> &'static str {
    match s {
        Stage::Detect => "détection",
        Stage::Convert => "conversion",
        Stage::Archive => "archivage",
        Stage::Redact => "masquage",
        Stage::Classify => "classification",
        Stage::Route => "routage",
        Stage::Distill => "synthèse",
        Stage::Plan => "plan d'écriture",
        Stage::Review => "revue",
        Stage::Apply => "écriture",
        Stage::Garden => "jardinage",
    }
}

pub fn mode_label(m: ThermalMode) -> &'static str {
    match m {
        ThermalMode::Performance => "Performance",
        ThermalMode::Balanced => "Équilibré",
        ThermalMode::Quiet => "Silencieux",
        ThermalMode::Auto => "Auto",
    }
}

pub fn regime_label(r: Regime) -> &'static str {
    match r {
        Regime::Full => "plein régime",
        Regime::Reduced => "réduit",
        Regime::Minimal => "minimal",
        Regime::Paused => "en pause",
    }
}

/// « 842 », « 12,3 k », « 1,2 M » (virgule décimale française).
pub fn format_tokens(n: u64) -> String {
    let unit = |v: f64, s: &str| format!("{v:.1} {s}").replace('.', ",");
    if n < 1_000 {
        n.to_string()
    } else if n < 1_000_000 {
        unit(n as f64 / 1_000.0, "k")
    } else {
        unit(n as f64 / 1_000_000.0, "M")
    }
}

fn result_label(s: JobState) -> &'static str {
    match s {
        JobState::NeedsReview => "à revoir",
        JobState::Failed => "échec",
        _ => "terminé",
    }
}

impl TraySummary {
    /// Texte court (info-bulle Windows/Linux), identique aux lignes du menu.
    pub fn tooltip(&self) -> String {
        let mut s =
            format!("Vault Keeper — {} job(s) actif(s), {} tokens aujourd'hui", self.active_total, format_tokens(self.tokens_today));
        if self.needs_review > 0 {
            s.push_str(&format!("\n{} note(s) à réviser", self.needs_review));
        }
        s.push_str(&format!("\nThermique : {} ({})", mode_label(self.mode), regime_label(self.regime)));
        if self.global_paused {
            s.push_str("\nPause globale");
        }
        if let Some(r) = &self.last_result {
            s.push_str(&format!("\nDernier : {} — {}", r.state, r.title));
        }
        s
    }
}

impl Engine {
    /// Résumé du tray, reconstruit à la demande (le shell l'appelle sur événement, jamais en boucle).
    pub fn tray_summary(&self) -> VkResult<TraySummary> {
        let active = self
            .queue
            .list_states(&[JobState::Running, JobState::Queued], MAX_LISTED_JOBS)?
            .into_iter()
            .map(|j| TrayJob { id: j.id, title: j.source.name, stage: stage_label(j.stage).into() })
            .collect();
        let counts = self.queue.counts()?;
        let active_total = counts.get("running").copied().unwrap_or(0).saturating_add(counts.get("queued").copied().unwrap_or(0)) as usize;
        let needs_review = counts.get("needs_review").copied().unwrap_or(0) as usize;
        let profile = self.profile();
        let day = today();
        let usage_day = self.queue.usage_by_provider_since(&day)?;
        let tokens_today = usage_day.values().fold(0u64, |acc, u| acc.saturating_add(u.tokens));
        let paused = self.queue.paused_scopes()?;
        let thermal_paused = self.thermal_paused_providers();
        let providers = profile
            .providers
            .iter()
            .map(|p| TrayProvider {
                id: p.id.clone(),
                paused: paused.contains(&PauseScope::Provider(p.id.clone())),
                thermal_paused: thermal_paused.contains(&p.id),
            })
            .collect();
        let last_result = self
            .queue
            .list_states(&[JobState::Applied, JobState::NeedsReview, JobState::Failed], 1)?
            .into_iter()
            .next()
            .map(|j| TrayResult { title: j.source.name, state: result_label(j.state).into() });
        let th = self.thermal_status();
        Ok(TraySummary {
            active,
            active_total,
            needs_review,
            tokens_today,
            mode: th.mode,
            regime: th.regime,
            global_paused: paused.contains(&PauseScope::Global),
            providers,
            last_result,
        })
    }
}
