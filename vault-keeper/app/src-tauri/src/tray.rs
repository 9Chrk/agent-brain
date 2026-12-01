//! Tray (barre de menus) : mince, dessine le `TraySummary` du moteur (Lot E2).
//! Mise à jour **par événements** : le pont `vk-event` envoie un signal, un fil dédié
//! reconstruit le menu au plus toutes les 500 ms. Au repos il dort sur le canal
//! (aucun sondage) ; l'animation ne tourne que si des jobs sont actifs.

use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::image::Image;
use tauri::menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Wry};
use vk_engine::tray::{format_tokens, mode_label, regime_label, tray_title, TraySummary};
use vk_engine::Engine;
use vk_types::system::ThermalMode;
use vk_types::PauseScope;

/// Icône de la barre de menus (44×44, niveaux de gris + alpha), embarquée à la compilation.
const TRAY_ICON: Image<'static> = tauri::include_image!("icons/tray-template.png");
/// Identifiant du tray pour `app.tray_by_id`.
const TRAY_ID: &str = "main";
/// Délai minimal entre deux reconstructions du menu.
const REBUILD_MIN: Duration = Duration::from_millis(500);
/// Cadence de l'animation du titre (seulement si des jobs sont actifs).
const FRAME_EVERY: Duration = Duration::from_millis(700);

const MODES: [(&str, ThermalMode); 4] = [
    ("mode:performance", ThermalMode::Performance),
    ("mode:balanced", ThermalMode::Balanced),
    ("mode:quiet", ThermalMode::Quiet),
    ("mode:auto", ThermalMode::Auto),
];

/// Demande de rafraîchissement ; les demandes rapprochées sont fusionnées par le fil.
#[derive(Clone)]
pub struct TrayRefresh(Sender<()>);

impl TrayRefresh {
    pub fn request(&self) {
        let _ = self.0.send(());
    }
}

fn disabled(app: &AppHandle, text: impl AsRef<str>) -> tauri::Result<MenuItem<Wry>> {
    MenuItem::new(app, text, false, None::<&str>)
}

pub(crate) fn show_window(app: &AppHandle, screen: Option<&str>) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
    if let Some(s) = screen {
        let _ = app.emit("vk-navigate", s);
    }
}

/// Construit le menu complet depuis le résumé.
fn build_menu(app: &AppHandle, s: &TraySummary) -> tauri::Result<Menu<Wry>> {
    let mut items: Vec<Box<dyn IsMenuItem<Wry>>> = vec![];
    let sep = |items: &mut Vec<Box<dyn IsMenuItem<Wry>>>| -> tauri::Result<()> {
        items.push(Box::new(PredefinedMenuItem::separator(app)?));
        Ok(())
    };
    if s.needs_review > 0 {
        items.push(Box::new(MenuItem::with_id(app, "nav:review", format!("À réviser ({})", s.needs_review), true, None::<&str>)?));
    }
    items.push(Box::new(MenuItem::with_id(app, "nav:drop", "Déposer / Coller", true, None::<&str>)?));
    items.push(Box::new(MenuItem::with_id(app, "nav:search", "Rechercher dans les coffres", true, None::<&str>)?));
    sep(&mut items)?;

    if s.active.is_empty() {
        items.push(Box::new(disabled(app, "Aucun job en cours")?));
    }
    for j in &s.active {
        items.push(Box::new(disabled(app, format!("{} — {}", j.title, j.stage))?));
    }
    if s.active_total > s.active.len() {
        items.push(Box::new(disabled(app, format!("… et {} autres", s.active_total - s.active.len()))?));
    }
    items.push(Box::new(disabled(app, format!("Tokens du jour : {}", format_tokens(s.tokens_today)))?));
    let last = match &s.last_result {
        Some(r) => format!("Dernier : {} — {}", r.state, r.title),
        None => "Dernier : aucun".to_string(),
    };
    items.push(Box::new(disabled(app, last)?));
    sep(&mut items)?;

    let mut modes: Vec<Box<dyn IsMenuItem<Wry>>> = vec![];
    for (id, m) in MODES {
        modes.push(Box::new(CheckMenuItem::with_id(app, id, mode_label(m), true, m == s.mode, None::<&str>)?));
    }
    modes.push(Box::new(PredefinedMenuItem::separator(app)?));
    modes.push(Box::new(disabled(app, format!("Régime actuel : {}", regime_label(s.regime)))?));
    let refs: Vec<&dyn IsMenuItem<Wry>> = modes.iter().map(|b| b.as_ref()).collect();
    items.push(Box::new(Submenu::with_items(app, format!("Thermique : {}", mode_label(s.mode)), true, &refs)?));

    items.push(Box::new(CheckMenuItem::with_id(app, "pause:global", "Pause globale", true, s.global_paused, None::<&str>)?));
    for p in &s.providers {
        let label = if p.thermal_paused { format!("Pause : {} (thermique)", p.id) } else { format!("Pause : {}", p.id) };
        items.push(Box::new(CheckMenuItem::with_id(
            app,
            format!("pause:provider:{}", p.id),
            label,
            // En pause thermique seule, la case n'est pas cliquable : la reprise est automatique.
            !(p.thermal_paused && !p.paused),
            p.paused || p.thermal_paused,
            None::<&str>,
        )?));
    }
    sep(&mut items)?;
    items.push(Box::new(MenuItem::with_id(app, "open", "Ouvrir Vault Keeper", true, None::<&str>)?));
    items.push(Box::new(MenuItem::with_id(app, "quit", "Quitter", true, None::<&str>)?));
    let refs: Vec<&dyn IsMenuItem<Wry>> = items.iter().map(|b| b.as_ref()).collect();
    Menu::with_items(app, &refs)
}

/// Reconstruit menu + titre + info-bulle ; retourne le nombre de jobs actifs.
fn refresh(app: &AppHandle, engine: &Engine, frame: usize) -> usize {
    // Le résumé (accès à la base) est calculé ici ; les opérations natives de menu passent
    // explicitement par le thread principal (exigence AppKit sur macOS).
    let Ok(s) = engine.tray_summary() else { return 0 };
    let active = s.active_total;
    let h = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(tray) = h.tray_by_id(TRAY_ID) {
            if let Ok(menu) = build_menu(&h, &s) {
                let _ = tray.set_menu(Some(menu));
            }
            let _ = tray.set_title(Some(tray_title(s.active_total, frame)));
            let _ = tray.set_tooltip(Some(s.tooltip()));
        }
    });
    active
}

fn on_menu(app: &AppHandle, id: &str) {
    if id == "open" {
        show_window(app, None);
        return;
    }
    if let Some(screen) = id.strip_prefix("nav:") {
        show_window(app, Some(screen));
        return;
    }
    if id == "quit" {
        app.exit(0);
        return;
    }
    let Some(ms) = app.try_state::<crate::ManagedState>() else { return };
    let Ok(s) = crate::ready_engine(&ms) else { return };
    let engine = s.engine.clone();
    let id = id.to_string();
    // Hors du thread principal : sauvegarde du profil et remise en file peuvent prendre du temps.
    std::thread::spawn(move || apply_menu_action(&engine, &id));
}

fn apply_menu_action(engine: &Engine, id: &str) {
    if let Some((_, m)) = MODES.iter().find(|(i, _)| *i == id) {
        let _ = engine.set_thermal_mode(*m);
    } else if id == "pause:global" {
        crate::toggle_pause(engine);
    } else if let Some(p) = id.strip_prefix("pause:provider:") {
        let scope = PauseScope::Provider(p.to_string());
        let now = engine.queue.is_paused(&scope).unwrap_or(false);
        let _ = engine.set_pause(scope, !now);
    }
}

/// Calcule le temps d'attente restant avant la prochaine reconstruction du menu (sans soustraction sur `Instant`, VK-100).
fn rebuild_wait(last: Option<Instant>, now: Instant, min_interval: Duration) -> Duration {
    match last {
        None => Duration::ZERO,
        Some(prev) => min_interval.saturating_sub(now.saturating_duration_since(prev)),
    }
}

/// Indique si le menu peut être reconstruit immédiatement (`last == None` ou délai écoulé) (VK-100).
fn should_rebuild_now(last: Option<Instant>, now: Instant, min_interval: Duration) -> bool {
    rebuild_wait(last, now, min_interval).is_zero()
}

/// Crée le tray, lance le fil de rafraîchissement et demande le premier rafraîchissement.
pub fn install(app: &AppHandle, engine: Arc<Engine>) -> tauri::Result<TrayRefresh> {
    let menu = Menu::with_items(app, &[&MenuItem::with_id(app, "quit", "Quitter", true, None::<&str>)?])?;
    // Icône monochrome « template » : macOS la teinte selon la barre de menus (clair/sombre).
    let _tray: TrayIcon = TrayIconBuilder::with_id(TRAY_ID)
        .icon(TRAY_ICON)
        .icon_as_template(true)
        .menu(&menu)
        .tooltip("Vault Keeper")
        .on_menu_event(|app, ev| on_menu(app, ev.id().as_ref()))
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                #[cfg(not(target_os = "macos"))]
                show_window(tray.app_handle(), None);
                #[cfg(target_os = "macos")]
                let _ = tray;
            }
        })
        .build(app)?;

    let (tx, rx) = mpsc::channel::<()>();
    let handle = app.clone();
    std::thread::spawn(move || {
        let (mut frame, mut active, mut last): (usize, usize, Option<Instant>) = (0, 0, None);
        loop {
            // Repos : bloqué sur le canal. Actif : réveil périodique pour l'animation seule.
            let msg = if active == 0 { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) } else { rx.recv_timeout(FRAME_EVERY) };
            match msg {
                Ok(()) => {
                    // Fusionne les rafales : attend le délai minimal, vide les demandes accumulées.
                    let now = Instant::now();
                    if !should_rebuild_now(last, now, REBUILD_MIN) {
                        std::thread::sleep(rebuild_wait(last, now, REBUILD_MIN));
                    }
                    while rx.try_recv().is_ok() {}
                    active = refresh(&handle, &engine, frame);
                    last = Some(Instant::now());
                }
                Err(RecvTimeoutError::Timeout) => {
                    frame = frame.wrapping_add(1);
                    let h = handle.clone();
                    let _ = handle.run_on_main_thread(move || {
                        if let Some(t) = h.tray_by_id(TRAY_ID) {
                            let _ = t.set_title(Some(tray_title(active, frame)));
                        }
                    });
                }
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
    });
    let r = TrayRefresh(tx);
    r.request();
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vk100_should_rebuild_now_starts_from_none_without_underflow() {
        let now = Instant::now();
        assert!(should_rebuild_now(None, now, REBUILD_MIN));
        assert_eq!(rebuild_wait(None, now, REBUILD_MIN), Duration::ZERO);

        assert!(!should_rebuild_now(Some(now), now, REBUILD_MIN));
        assert_eq!(rebuild_wait(Some(now), now, REBUILD_MIN), REBUILD_MIN);

        let later = now + REBUILD_MIN;
        assert!(should_rebuild_now(Some(now), later, REBUILD_MIN));
        assert_eq!(rebuild_wait(Some(now), later, REBUILD_MIN), Duration::ZERO);
    }
}
