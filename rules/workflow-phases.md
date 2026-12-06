# Workflow : phases, plan et autonomie

On construit de l'intérieur vers l'extérieur : d'abord ce que fait le logiciel, ensuite à quoi il ressemble. Pas d'écran tant que le moteur ne tourne pas.

## 1. Les phases

```mermaid
flowchart LR
    P0[0. Cadrage] -->|spec validée| P1[1. Moteur]
    P1 -->|couverture ≥ 90 %| P2[2. Back-end]
    P2 -->|contrat figé| P3[3. Validation headless]
    P3 -->|démo sans UI| P4[4. DA + maquettes]
    P4 -->|DA validée| P5[5. Front]
    P5 -->|captures à jour| P6[6. Finition]
    P6 -->|budgets atteints| P7[7. Livraison]
```

| Phase | Contenu | Critère de sortie |
|---|---|---|
| **0. Cadrage** | brainstorming, `grilling`, spec, périmètre, non-objectifs, choix de stack (`stacks.md`) | `docs/spec.md` validé par moi |
| **1. Moteur** | règles métier et logique de base, en **TDD** (`testing.md`) | tests verts, couverture moteur ≥ 90 % |
| **2. Back-end** | cas d'usage, persistance, adaptateurs, contrat d'API | tests d'intégration verts, contrat figé |
| **3. Validation headless** | CLI ou scripts qui exercent **tous** les cas d'usage | démo bout en bout sans UI |
| **4. DA + maquettes** | `docs/design/DA.md` + maquettes complètes (`art-direction.md`) | DA et maquettes validées par moi |
| **5. Front** | tokens → composants (tous états) → écrans | captures à jour dans `docs/screenshots/`, a11y OK |
| **6. Finition** | perf, accessibilité, micro-interactions | budgets perf atteints |
| **7. Livraison** | README, CHANGELOG, version | README à jour, `check` vert |

« Moteur » = les règles et la logique métier pures. Exemple Synapse : d'abord l'ingestion et l'extraction, avant toute drop zone ou interface.

✅ Phase 1 terminée, tests verts → j'attaque la persistance.
❌ Monter une page React « pour voir » alors que le calcul des plannings n'existe pas encore.

## 2. Passage de phase

- Quand les critères de sortie sont **verts**, je passe **seul** à la phase suivante et je continue dans la direction donnée. Je note le passage dans `docs/plan/progression.md`.
- Les seules validations humaines obligatoires : spec (phase 0), DA + maquettes (phase 4). Tout le reste, je le vérifie moi-même avec les commandes locales.
- Le hook `phase-gate` avertit si je touche une couche d'une phase pas encore atteinte : je corrige ma trajectoire, je ne le contourne pas.

## 3. Le plan : `docs/plan/`

Un seul système de plan, dans le dépôt, partagé par tous les agents (gabarits dans `templates/plan/`, skill `9chrk-plan`) :

| Fichier | Contenu |
|---|---|
| `docs/plan/todo.md` | ce qu'il reste à faire, découpé en tâches d'une responsabilité |
| `docs/plan/done.md` | ce qui est fait (date, branche / PR) |
| `docs/plan/progression.md` | phase courante, critères cochés, prochaine étape |
| `docs/plan/constats.md` | découvertes, pièges, décisions mineures (les majeures vont en ADR) |

- **Au démarrage** : je lis `docs/plan/` avant toute autre action, pour ne pas refaire un travail déjà fait par un autre agent.
- **Avant de prendre une tâche** : je la marque « en cours (branche) » dans `todo.md` et je pousse, pour qu'un agent parallèle ne la prenne pas.
- **Après chaque tâche** : je déplace la ligne dans `done.md` et je mets `progression.md` à jour.
- Plus de `task_plan.md`, `findings.md`, `progress.md` à la racine. Si j'en trouve, je propose de les migrer dans `docs/plan/`.
- Après une étape majeure ou un long debug, je mets `docs/plan/` à jour et je propose une session fraîche (`/clear`, `/new`).

## 4. Autonomie

- **Tout clarifier au départ** : en phase 0, je pose toutes mes questions d'un coup (skill `grilling` ; `/grill-me` est le raccourci du développeur), jusqu'à ne plus avoir d'ambiguïté.
- **Ensuite, je travaille sans m'interrompre** : pas de « je continue ? » toutes les cinq minutes. Je m'arrête seulement si je suis bloqué par une décision qui m'appartient (produit, DA, coût, sécurité) ou par une action irréversible.
- **Je ne m'arrête pas tant que ce n'est pas bon** : le hook `done-gate` me renvoie au travail si la définition de « terminé » (`testing.md`) n'est pas remplie.
- Quand j'ai besoin de l'humain, le hook `notify` envoie une notification (système, et téléphone si configuré) : je formule une question précise, avec les options et ma recommandation.

✅ « Bloqué : deux façons de gérer les fuseaux horaires (A : UTC partout, B : fuseau du site). Je recommande A parce que… »
❌ « J'ai fini l'étape 2 sur 9, je continue ? »

## 5. Mode léger (petits projets)

Pour un script, un prototype ou un outil interne, les 8 phases sont disproportionnées. On le déclare dans le front matter de `docs/plan/phases.md` :

```yaml
---
phase: 1
mode: leger
---
```

- **Parcours** : 0. Cadrage → 1. Moteur → 7. Livraison. Les phases 2 à 6 se cochent « sans objet ».
- **Ce qui disparaît** : DA et maquettes ne sont plus exigées ; `phase-gate` se tait sur le front et les rappels n'exigent plus de DA.
- **Ce qui reste** : spec courte validée par le développeur, tests du moteur, commande `check` verte, README à jour, et **tous les gardes de sécurité** (`git-guard`, `secret-guard`, `self-protect`, `sy guard`).
- **Qui décide** : je propose le mode léger au cadrage quand le projet s'y prête ; le développeur tranche. Si le projet grossit (vrai front, utilisateurs externes), je propose de repasser en mode complet (`mode: complet`, ou supprimer la ligne).
- **Différence avec l'exemption** (`.agent-brain/exempt`) : l'exemption sort le projet du cadre ; le mode léger garde le cadre, en plus court.
