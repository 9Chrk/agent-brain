---
name: 9chrk-project-bootstrap
description: À utiliser quand on démarre un nouveau projet (« nouveau projet », « on lance », « crée le dépôt », « initialise », dossier vide ou sans AGENTS.md), ou quand un projet existant n'a pas encore AGENTS.md / docs/plan / docs/adr / LICENSE / CHANGELOG / CONTRIBUTING / commande de vérification locale et qu'il faut proposer sa mise en conformité au cadre agent-brain v2.
---

# 9chrk-project-bootstrap

Met un projet sur les rails dès la première minute : charte, documents, plan multi-agents, ADR, arborescence
modules/MVC, vérification locale, CI minimale. Le script fait la partie mécanique ; toi, tu fais le choix de
stack et tu le fais valider.

## Avant toute chose : faut-il appliquer le cadre ?

| Situation | Action |
|---|---|
| `.agent-brain/exempt` présent | **Ne rien faire.** Le cadre ne s'applique pas (seules les règles de sécurité restent). |
| Projet académique / de cours, script jetable, petit script, prototype | Demander : « On le traite comme un vrai projet ou on l'exempte ? ». Si exempté : `mkdir -p .agent-brain && touch .agent-brain/exempt`. |
| Dossier vide / nouveau projet | Bootstrap complet (ci-dessous). |
| Projet existant | **Audit seulement** (`--migrate`), montrer la liste des écarts, n'appliquer qu'après un « oui » explicite. |

## Procédure (nouveau projet)

1. **Cadrer en un seul tour** : but du projet en une phrase, public, contraintes (performance, plateformes,
   hors ligne, données). S'il manque l'essentiel, poser les questions groupées ; sinon avancer.
2. **Choisir la stack, argumentée, avec une alternative** (lire `references/choix-stack.md`) :
   > Stack proposée : **Rust + React/TS (Tauri)** — parce que … · Alternative : **Rust natif (egui)** si la
   > fluidité prime sur la richesse d'UI, au prix de … · Je pars sur la première sauf avis contraire.
3. **Lancer le script** depuis la racine du projet :
   ```sh
   sh "${AGENTS_HOME:-$HOME/.agents}/skills/9chrk-project-bootstrap/scripts/bootstrap.sh" \
     --stack tauri --name mon-projet --author "<ton-nom>" --description "pitch en une phrase" --dry-run .
   ```
   (Par défaut, `brain.conf` fournit `AUTHOR_NAME`.) Relire la sortie, puis relancer sans `--dry-run`. Stacks : `rust`, `ts-react`, `python`, `tauri`.
   Licence : MIT par défaut ; une autre seulement si c'est justifié (ex. Apache-2.0 pour une clause de brevets),
   avec `--license ID --license-file texte.txt` et la justification dans l'ADR 0001.
4. **Compléter les placeholders restants** que le script liste en fin de sortie (`{{...}}`), jamais en laisser.
5. **Initialiser l'outillage de la stack** sans écraser ce qui existe : `cargo init`, `npm create vite@latest`
   + Tailwind + shadcn/ui, `pyproject.toml` (pas `uv`). Ajouter les scripts `typecheck`, `lint`, `test`,
   `build` attendus par `scripts/check-ts-react.sh`.
6. **ADR 0001 « Choix de la stack »** via la skill `9chrk-adr` (contexte, options, décision, conséquences).
7. **Diagramme d'architecture** Mermaid (décision K, skill `9chrk-diagrams`) dans la section 🧬 du
   README, à partir de la stack retenue : front, back, modules, core, infra. Jamais de schéma ASCII.
   **README** via `9chrk-readme-writer` ; **premières tâches** dans `docs/plan/a-faire.md` via `9chrk-plan`.
8. **Vérifier** : `sh scripts/check.sh` doit passer (même avec zéro test), puis premier commit sur une branche
   (`init/bootstrap`), push, PR.

## Ce que crée le script

`AGENTS.md` (+ lien `CLAUDE.md`), `README.md`, `LICENSE`, `CHANGELOG.md`, `CONTRIBUTING.md`,
`docs/plan/{README,a-faire,fait,progression,constats,phases}.md`, `docs/adr/`, `scripts/check.sh` +
`scripts/check-<stack>.sh`, `.github/workflows/ci-<stack>.yml`, arborescence `src/{core,modules,infra,app}`.
Gabarits : `${AGENTS_HOME}/templates/…` en priorité, sinon ceux de secours dans `assets/`.
Idempotent : un fichier existant n'est **jamais** réécrit (`= existe déjà`).

## Projet existant (migration)

```sh
sh .../bootstrap.sh --migrate .          # liste les écarts, n'écrit rien (code 0)
sh .../bootstrap.sh --apply --stack rust . # seulement après accord : crée ce qui manque
```
Présenter la liste telle quelle, proposer un ordre (charte → plan → vérification locale → reste), signaler
`task_plan.md` / `findings.md` / `progress.md` à migrer vers `docs/plan/`. Ne jamais déplacer de code
existant dans `src/modules/` sans un plan validé.

## Critères de sortie
- [ ] `sh scripts/check.sh` vert ; aucun `{{...}}` restant (`grep -rn '{{' --exclude-dir=.git .`).
- [ ] Diagramme d'architecture Mermaid présent et valide (`mermaid-check.mjs README.md docs/`).
- [ ] ADR 0001 écrite ; `docs/plan/a-faire.md` contient les premières tâches ; `phases.md` en phase 0.
- [ ] Aucune attribution à une IA (auteur de la licence = l'utilisateur).

## Exemples
✅ « Nouveau projet de planning d'équipe pour une PME » → stack proposée + alternative, `--dry-run`, création,
ADR 0001, README, plan, check vert.
❌ Lancer `--apply` sur un dépôt existant parce que « c'est mieux rangé » sans avoir montré l'audit.
❌ Bootstrapper un TP de cours sans demander s'il est exempté.
❌ Laisser `Copyright (c) 2026 Claude` : le script refuse les auteurs « agent », passer `--author`.
