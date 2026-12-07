# Progression — agent-brain

## 2026-12-07 · Extension de la feuille de route complète A → Z (V1 → V3, T-007 à T-022)

- **Fait** : enrichissement de `docs/plan/a-faire.md` et `docs/plan/phases.md` avec l’ensemble des tâches V2 et V3 (`T-015` à `T-022`) : support multi-clients (Gemini CLI, Cursor), compatibilité Windows complète & CI multi-OS, `brain skills`, `brain project check/exempt/skip`, préréglages de profil au 1er lancement, `brain stats` (observabilité locale zéro contenu), durcissement + tests adversariaux des hooks (< 150 ms), et livraison finale `v1.0.0`.
- **Vérifié** : documentation seule, aucun script modifié.
- **Suite** : exécution autonome par vagues (`V1` → `V2` → `V3`) par les agents cloud.

## 2026-12-07 · Planification autonomie complète (vague cloud)

- **Fait** : clôture de T-006 dans `fait.md` (PR #52 et #53 déjà mergées) ; audit complet des deux dépôts (`agent-brain` + `Synapse`) ; création de la feuille de route détaillée `T-007` à `T-014` dans `docs/plan/a-faire.md` et recensement des constats `C-003` à `C-005` dans `docs/plan/constats.md` pour exécution autonome par agents cloud.
- **Vérifié** : documentation seule, aucun script modifié.
- **Constats** : C-003 (`install.sh --depth 1`), C-004 (`sy` sans Rust), C-005 (reliquats personnels).
- **Suite** : exécuter `T-007` à `T-014` en branches/PR séparées en parallèle des tâches `Synapse` (`T-001` à `T-011`).

## 2026-12-07 · Jawad @ feat/fork-friendly

- **Fait** : préparation du dépôt au fork et à la synchro multi-machines (T-006) : `brain.conf`, dé-personnalisation des gabarits (`{{GITHUB_USER}}`), accueil premier lancement + choix DA personnelle dans `brain setup`, préfixes de skills maison configurables tout en gardant `9chrk-` sur les skills d’origine, surcharge locale `~/.config/agent-brain/hooks.conf`, nouveaux gabarits d’ingénierie (`.editorconfig`, `.env.example`, PR template, `SECURITY.md`), correctif `paths:` dans `hooks-tests.yml`.
- **Vérifié** : `sh tests/smoke.sh`, `sh hooks/tests/run.sh` (avec `shellcheck`), `sh scripts/skills-audit.sh` verts.

## 2026-12-06 · Jawad @ refactor/brain-modules

- **Fait** : revue du dépôt ; correctifs des gardes (PR #42, #48, Synapse #2) ; charte mémoire unifiée (#43) ; références grilling (#44) ; règle de routage allégée (#45) ; shellcheck obligatoire (#46) ; mode léger (#47) ; brain découpé en modules et plan créé (T-001)
- **Vérifié** : `sh hooks/tests/run.sh` vert sur chaque branche de hooks ; `sh tests/smoke.sh` vert sur refactor/brain-modules
- **Constats** : C-001, C-002
- **Suite** : merger les PR, `brain apply` sur chaque machine, T-004
