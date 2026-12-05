---
name: 9chrk-diagrams
description: À utiliser dès qu'un document (README, ADR, spec, DA, plan, règles, note) doit montrer une architecture, des modules, un flux, des appels entre couches, un parcours d'écrans, des états, un schéma de données ou un planning, quand on s'apprête à dessiner un schéma en caractères ASCII, ou quand du code a changé et qu'un diagramme existant le décrit.
---

# 9chrk-diagrams

Décision K : toute architecture, tout flux, toute relation se représente avec de **vrais diagrammes
Mermaid** (blocs ```` ```mermaid ````, rendus nativement par GitHub et Obsidian), **jamais en ASCII**.
L'arborescence de fichiers peut rester un arbre texte, mais elle ne remplace jamais le diagramme
d'architecture. Les diagrammes sont mis à jour **dans le même commit** que le code qu'ils décrivent.

## Choisir le type

| Ce qu'on montre | Type |
|---|---|
| Architecture, modules, dépendances | `flowchart` (ou `C4Context` / `C4Container`) |
| Modèle MVC d'un module, entités, classes | `classDiagram` |
| Parcours utilisateur dans le code, appels entre couches, API | `sequenceDiagram` |
| Cycle de vie d'un objet ou d'un écran | `stateDiagram-v2` |
| Parcours d'écrans (DA, maquettes) | `flowchart` (ou `stateDiagram-v2`) |
| Données, schéma de base | `erDiagram` |
| Phases, planning | `gantt` ou `timeline` |

Modèles prêts à adapter : `references/modeles.md`.

## Procédure
1. Choisir le type (tableau), partir du modèle, nommer les nœuds comme dans le code (modules, types) avec
   des libellés français.
2. Un diagramme = une idée, ≤ ~15 nœuds ; sinon une vue d'ensemble + un diagramme par zone.
3. Vérifier :
   ```sh
   node "${AGENTS_HOME:-$HOME/.agents}/skills/9chrk-diagrams/scripts/mermaid-check.mjs" README.md docs/
   ```
   Rendu réel si `mmdc` (`@mermaid-js/mermaid-cli`) est installé, sinon contrôle léger (type, `end`,
   crochets, guillemets). Le script signale aussi tout schéma ASCII restant.
4. Si le diagramme décrit du code : le mettre à jour à chaque changement de ce code (`9chrk-impact-review`
   le vérifie).

## Où les diagrammes vivent
| Document | Diagrammes attendus |
|---|---|
| README `🧬 Architecture` | `flowchart` des modules et dépendances (`9chrk-readme-writer`) |
| `src/modules/<m>/README.md` | `classDiagram` du module (+ `sequenceDiagram` du cas d'usage principal) (`9chrk-module-scaffold`) |
| `docs/adr/NNNN-*.md` | avant/après de la décision quand elle touche la structure (`9chrk-adr`) |
| `docs/design/DA.md`, `docs/design/maquettes/README.md` | parcours d'écrans (`9chrk-art-direction`, `9chrk-mockups`) |
| `docs/plan/phases.md` | `gantt` ou `timeline` des phases |
| `docs/spec.md` | `stateDiagram-v2`, `erDiagram` selon le domaine |

## Exemples
✅ README avec un `flowchart LR` front → API → modules → core, et l'arbre `📂 Structure du dépôt` à part.
❌ Un bloc ```` ```text ```` avec `[Vue] ---> [Core]` et des `│ ▼`.
❌ Changer le module `booking` de dépendance sans mettre à jour le diagramme du README.
