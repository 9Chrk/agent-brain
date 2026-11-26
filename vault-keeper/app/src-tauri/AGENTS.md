# app/src-tauri

**Rôle** : shell Tauri 2. Commandes IPC **minces** (`src/lib.rs`, aucune logique métier), pont d'événements `vk-event`, tray (ouvrir / pause / quitter), raccourci global ⌘/Ctrl+Shift+P, notifications discrètes (≤ 1 / 30 s), fermeture = reste dans le tray.

**Sécurité** : CSP stricte (`tauri.conf.json` : `connect-src ipc: http://ipc.localhost`, aucun domaine distant), `freezePrototype`, capabilities minimales (`capabilities/default.json` : pas de http/shell/fs/updater). `set_secret` est en écriture seule.

**Commandes de file** : `retry`, `cancel`, `purge` (→ `PurgeReport`), `undo_job`, `undo_hours`.

**Ajouter une commande** : fonction `#[tauri::command]` → `generate_handler!` → `app/ui/src/ipc/api.ts` (+ `mock.ts`). Voir `docs/extending/add-screen.md`.
