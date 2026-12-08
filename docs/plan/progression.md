# Progression — agent-brain

## 2026-12-08 · `T-011` (Bascule MCP vers `sy mcp` natif avec repli `mcp-obsidian`)

- **Fait** : ajout de `sy_bin_path()` / `sy_supports_mcp()` (`lib/brain/synapse.sh`), câblage du serveur MCP natif `synapse` (`sy mcp`) pour Claude Code, Codex, Gemini CLI et Cursor dans `lib/brain/wiring.sh` avec repli automatique sur `mcp-obsidian`, mise à jour du libellé `setup_screen` (`commands.sh`) et de la charte (`charter/40-obsidian.md`, `charter/60-synapse.md`, `rules/obsidian.md`).
- **Vérifié** : `wc -l`, `sh -n`, `jq empty`, `sh tests/smoke.sh` (groupe 21 : `sy mcp` natif + idempotence + repli `mcp-obsidian`), `sh hooks/tests/run.sh` (`shellcheck` inclus) et `sh scripts/skills-audit.sh`.
- **Suite** : enchaîner `T-019`, `T-020`, `T-016`, `T-021`, `T-013`, `T-022`.

## 2026-12-08 · `T-010` (`brain install-sy` & canal release vérifié pour `sy`)

- **Fait** : ajout de `brain install-sy`, du paramètre `SYNAPSE_CHANNEL` (`auto` | `release` | `source` | `off`), du module `lib/brain/synapse.sh` pour le téléchargement vérifié obligatoirement par `SHA256SUMS` (`sy_download`, `sy_sha256`, `install_sy_release`) avec installation atomique dans `~/.local/bin/sy`, et de la détection/protection du bundle desktop `Synapse.app` (`sy_managed_by_app` + `SYNAPSE_APP_DIR`) dans `synapse.sh`, `update.sh`, `wiring.sh`, `doctor.sh` et `hooks/lib/common.sh`. Résout le constat `C-004`.
- **Vérifié** : `sh -n`, `jq empty`, `sh tests/smoke.sh` (groupe 20 offline avec `file://` : install, idempotence, rejet checksum invalide, protection `.app`, `brain update` release), `sh hooks/tests/run.sh` (`shellcheck` inclus) et `sh scripts/skills-audit.sh`.
- **Suite** : après `Synapse T-006` (`sy mcp`), enchaîner `T-011`, `T-019`, `T-020`, `T-016`, `T-021`, `T-013`, `T-022`.

## 2026-12-08 · Intégration des PR #56 à #63 (`T-007`, `T-008`, `T-009`, `T-012`, `T-014`, `T-015`, `T-017`, `T-018`)

- **Fait** : résolution des conflits, validation complète et fusion sur `main` des PR #57 (`T-014`), #58 (`T-007`), #59 (`T-008`), #60 (`T-009`), #61 (`T-015`), #62 (`T-017`) et #63 (`T-018`), et synchronisation de `docs/plan/` avec la #56 (`T-012`) déjà mergée (`fait.md`, `phases.md`, `constats.md`, `a-faire.md`).
- **Vérifié** : `sh -n`, `jq empty`, contrôle d'absence de chemins legacy, `sh tests/smoke.sh` (tous les scénarios dont #13 à #19 verts), `sh hooks/tests/run.sh` avec `shellcheck` (671/671 réussis) et `sh scripts/skills-audit.sh` (0 erreur).
- **Suite** : après fusion côté `Synapse`, enchaîner les tâches débloquées (`T-016`, `T-019`, `T-020`, `T-021`, puis `T-010`, `T-011`, `T-013`, `T-022`).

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
