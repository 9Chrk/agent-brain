# app/src-tauri

**Rôle** : shell Tauri 2. Commandes IPC **minces** (`src/lib.rs`, aucune logique métier), pont d'événements `vk-event`, tray dynamique (`src/tray.rs`, voir ci-dessous), raccourci global ⌘/Ctrl+Shift+P, notifications discrètes (≤ 1 / 30 s), fermeture = reste dans le tray.

**Sécurité** : CSP stricte (`tauri.conf.json` : `connect-src ipc: http://ipc.localhost`, aucun domaine distant), `freezePrototype`, capabilities minimales (`capabilities/default.json` : pas de http/shell/fs/updater). `set_secret` est en écriture seule.

**Commandes de file** : `retry`, `cancel`, `purge` (→ `PurgeReport`), `undo_job`, `undo_hours`.

**Historique** : `history(limit)`, `history_diff(job, path)` (lecture seule) et `open_in_obsidian(job, path)`. Cette dernière obtient l'URL via `Engine::obsidian_url_for` (chemin validé contre le journal d'annulation du job), vérifie qu'elle commence par `obsidian://open?` puis l'ouvre avec `tauri-plugin-opener` **appelé uniquement depuis Rust** (`app.opener().open_url`). Le plugin est enregistré mais aucune permission `opener:*` n'est donnée à la fenêtre (`check-boundaries.sh` l'interdit) : le front ne peut rien ouvrir lui-même. Aucun réseau (schéma d'application local) ; pas de `process::Command` dans le code du projet.

**Thermique (E1)** : `thermal_status` et `set_thermal_mode(mode)` (persiste `app.thermal_mode`) ; le setup lance `Engine::spawn_thermal(OsProbe)` et garde le handle dans `AppState`. L'événement `system_changed` passe par le pont `vk-event`. Pas d'écran UI pour l'instant (`api.ts` / `mock.ts` seulement).

**Tray (E2)** : `src/tray.rs` ne fait que dessiner `Engine::tray_summary()` (logique et libellés dans `vk-engine/src/tray.rs`). Titre `⟡` au repos, `⟡ N` avec N jobs actifs ; menu : jobs en cours + étape (5 max), tokens du jour, dernier résultat, sous-menu thermique (4 cases Performance / Équilibré / Silencieux / Auto + régime actuel), pause globale, une case de pause par fournisseur (`pause:provider:<id>`), Ouvrir, Quitter. Info-bulle = même résumé (Windows/Linux). **Mise à jour par événements** : `bridge_events` envoie un signal (JobUpdated, UsageRecorded, PauseChanged, SystemChanged) à un fil dédié qui reconstruit le menu au plus toutes les 500 ms (rafales fusionnées) ; au repos il dort sur le canal, aucun sondage. **Animation** : seulement si des jobs sont actifs, le titre alterne ⟡ ◇ ⟡ ◆ toutes les 700 ms (menu non reconstruit). Recette : `docs/architecture/thermal.md`.

**Ajouter une commande** : fonction `#[tauri::command]` → `generate_handler!` → `app/ui/src/ipc/api.ts` (+ `mock.ts`). Voir `docs/extending/add-screen.md`.
