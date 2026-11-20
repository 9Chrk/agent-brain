# vk-onboarding

**Rôle** : moteur du QCM `presets/questionnaire.yaml` (single/multi/text/path/number, `next`, `only_if`, effets `preset` / `set`), construction du profil (fusion profonde), détection des dossiers existants, `CUSTOM_NEEDS.md` (besoin + profil anonymisé + recettes pertinentes + prompt prêt à coller).

**Invariants** : presets en chemin relatif sûr ; options inconnues refusées ; profil final validé par `vk-config`.

**Étendre** : `docs/extending/add-question.md` (aucun code).

**Tests** : `cargo test -p vk-onboarding` (valide le questionnaire et **tous** les presets livrés).
