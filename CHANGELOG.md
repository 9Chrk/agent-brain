# Journal des modifications

Toutes les évolutions notables d’agent-brain sont consignées ici.

Le format suit [Keep a Changelog](https://keepachangelog.com/fr/1.1.0/) et le projet respecte le [versionnage sémantique](https://semver.org/lang/fr/).

## [Non publié]

### Ajouté

- Règles détaillées dans `rules/` : phases de travail, architecture modules + MVC, DA de projet et DA personnelle, qualité du code, Git, tests, impact, diagrammes Mermaid, stacks, dépendances, README, Obsidian, skills, synchronisation.
- Gabarits de projet : README (5 variantes), DA et tokens, maquettes, plan multi-agents `docs/plan/`, ADR, spec, licence, CHANGELOG, CONTRIBUTING, vérification locale, CI, arborescences types.
- Hooks bloquants (`git-guard`, `secret-guard`, `self-protect`, `done-gate`) et d’avertissement (`phase-gate`, `arch-guard`, `layer-guard`, `size-guard`, `token-guard`, `post-tool-lint`, `readme-drift`), avec leurs tests.
- Notifications système et téléphone (`notify`), journal des sous-agents, routage des prompts.
- Skills maison `9chrk-*` : bootstrap de projet, plan, passage de phase, DA, maquettes, module, README, ADR, revue d’impact, forge de skills, diagrammes Mermaid (choix du type et validation).
- Audit des skills (`scripts/skills-audit.sh`) et épinglage des versions dans `.skill-lock.json`.
- Skill `grilling`, dont dépend `grill-me`.

### Modifié

- `AGENTS.md` devient une charte courte qui renvoie vers `rules/`.
- `install.sh` fusionne les hooks dans les réglages de Claude Code et Codex (`--dry-run`, `--no-hooks`).
- `sy-session-start` met à jour `~/.agents` au démarrage et injecte le contexte du projet.

### Supprimé

- Skills redondantes ou inutilisées : `dev`, `banner-design`, `slides`, `webapp-testing`, `handoff`, `cv-builder`, `token-saver-codex`, `stageshow`, `diagnosing-superpowers`, `codex-better-subagents`, `planning-with-files`, `using-superpowers`.
