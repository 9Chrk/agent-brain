# vk-onboarding

**Rôle** : moteur du QCM `presets/questionnaire.yaml` (single/multi/text/path/number, `next`, `only_if`, effets `preset` / `set`), construction du profil (fusion profonde), détection des dossiers existants, `CUSTOM_NEEDS.md` (besoin + profil anonymisé + recettes pertinentes + prompt prêt à coller).

**Invariants** : presets en chemin relatif sûr ; options inconnues refusées ; profil final validé par `vk-config`.

**Étendre** : `docs/extending/add-question.md` (aucun code).

**Scan du coffre** : `scan_vault_path(&str) -> VaultScan` (`scan.rs`, lecture seule, borné : profondeur 2, 2000 entrées, 50 coffres ; ignore cachés / `node_modules` / liens symboliques) → `Vault | Parent | Empty | Missing | InsideVault | Invalid`.

**Presets d'usage** : `list_usage_presets` / `preview_usage_preset` / `apply_usage_preset` (`presets.rs`) — ajout sans écrasement, idempotent ; le profil est écrit par l'appelant via `vk-config` (`set_profile`). Voir `presets/AGENTS.md`.

**Tests** : `cargo test -p vk-onboarding` (valide le questionnaire et **tous** les presets livrés).
