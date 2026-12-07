# Progression — agent-brain

## 2026-12-07 · Jawad @ feat/fork-friendly

- **Fait** : préparation du dépôt au fork et à la synchro multi-machines (T-006) : `brain.conf`, dé-personnalisation des gabarits (`{{GITHUB_USER}}`), accueil premier lancement + choix DA personnelle dans `brain setup`, préfixes de skills maison configurables tout en gardant `9chrk-` sur les skills d’origine, surcharge locale `~/.config/agent-brain/hooks.conf`, nouveaux gabarits d’ingénierie (`.editorconfig`, `.env.example`, PR template, `SECURITY.md`), correctif `paths:` dans `hooks-tests.yml`.
- **Vérifié** : `sh tests/smoke.sh`, `sh hooks/tests/run.sh` (avec `shellcheck`), `sh scripts/skills-audit.sh` verts.

## 2026-12-06 · Jawad @ refactor/brain-modules

- **Fait** : revue du dépôt ; correctifs des gardes (PR #42, #48, Synapse #2) ; charte mémoire unifiée (#43) ; références grilling (#44) ; règle de routage allégée (#45) ; shellcheck obligatoire (#46) ; mode léger (#47) ; brain découpé en modules et plan créé (T-001)
- **Vérifié** : `sh hooks/tests/run.sh` vert sur chaque branche de hooks ; `sh tests/smoke.sh` vert sur refactor/brain-modules
- **Constats** : C-001, C-002
- **Suite** : merger les PR, `brain apply` sur chaque machine, T-004
