# ADR 0001 — Tauri 2 pour le shell desktop
**Statut** : accepté (v0.1). **Contexte** : app installable sur 3 OS, surface d'attaque minimale.
**Décision** : Tauri 2 (webview native, capabilities, CSP, bundler intégré) plutôt qu'Electron (≈150 Mo, Node complet dans le process).
**Conséquences** : binaire léger ; Linux nécessite WebKitGTK ; Tauri tire `reqwest`/`hyper` seulement pour Android/iOS — `deny.toml` restreint l'analyse aux cibles desktop.
