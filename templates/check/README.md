<!--
  Mode d’emploi des gabarits de vérification locale (aucun placeholder dans ce fichier).
  Placeholders des gabarits : {{CRATE_MOTEUR}} (Rust), {{PAQUET}} (Python) — documentés en tête de chacun.
-->

# Vérification locale unique

Chaque projet expose **une seule commande** qui enchaîne format, lint, typecheck, tests (avec couverture du moteur ≥ 90 %) et build. C’est l’outil de vérification de l’agent, à lancer avant chaque commit ; la CI (`templates/ci/`) appelle exactement la même commande.

| Stack | `justfile` (recommandé) | `Makefile` (si `just` absent) |
| --- | --- | --- |
| Rust (back, moteur, CLI) | `rust/justfile` | `rust/Makefile` |
| React + TypeScript (front) | `ts-react/justfile` | `ts-react/Makefile` |
| Python | `python/justfile` | `python/Makefile` |

`scripts/check.sh` est l’alternative sans dépendance (POSIX `sh`) : il détecte les stacks présentes à la racine et dans `back/`, `front/`, `src-tauri/`, et lance les mêmes étapes. `--fast` saute couverture et build pour la boucle de développement.

## Choisir

- **Un seul langage** : copier le `justfile` de la stack à la racine.
- **Plusieurs stacks** (ex. `back/` Rust + `front/` React, ou Tauri) : un `justfile` par dossier, et à la racine :

  ```just
  check:
      just back/check
      just front/check
  ```

  ou simplement `scripts/check.sh`, qui parcourt les dossiers tout seul.
- Le nom retenu (`just check`, `make check` ou `sh scripts/check.sh`) est reporté tel quel dans `{{CMD_CHECK}}` de l’`AGENTS.md`, du README et du CONTRIBUTING du projet.

## Outils attendus

| Stack | Outils |
| --- | --- |
| Rust | `rustfmt`, `clippy`, `cargo-llvm-cov` |
| TypeScript | `pnpm`, `prettier`, `eslint` (+ `eslint-plugin-boundaries`), `typescript`, `vitest` + `@vitest/coverage-v8` |
| Python | `venv` + `pip` (jamais `uv`), `ruff`, `mypy`, `pytest` + `pytest-cov` |
