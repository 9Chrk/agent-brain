# Architecture : modules verticaux + MVC élargi

Objectif : qu'un agent puisse travailler sur un module sans casser les autres, et que n'importe qui comprenne où vit chaque chose.

## 1. Une tâche = une responsabilité (non négociable)

- **Un dépôt = un projet.** Jamais de dépôt fourre-tout.
- **Un module = une fonctionnalité.**
- **Un fichier = une responsabilité.**

✅ `modules/booking/`, `modules/cancellation/`, `modules/invoicing/`.
❌ `utils.ts` de 700 lignes qui mélange formatage de dates, appels HTTP et calcul de prix.
❌ Ajouter un deuxième outil sans rapport dans le dépôt de Synapse « parce que c'est pratique ».

## 2. Arborescence de référence (à adapter au langage)

```text
src/
├── core/                  # noyau partagé SANS I/O : types, erreurs, utilitaires purs
├── modules/
│   └── <feature>/         # 1 module = 1 capacité métier (tranche verticale)
│       ├── model/         # entités, règles métier, invariants, ports (interfaces)
│       ├── controller/    # cas d'usage : orchestrent le model, aucune logique d'affichage
│       ├── view/          # présentation : composants UI OU sérialisation API / CLI
│       └── index.*        # API publique du module — seul point d'entrée
├── infra/                 # adaptateurs : base de données, HTTP, fichiers, LLM
└── app/                   # composition : câblage, routing, point d'entrée
docs/
├── plan/  adr/  design/  screenshots/
```

Cet arbre montre **où** ranger les fichiers ; les relations se montrent en Mermaid (§3, `diagrammes.md`).

**MVC élargi, pas strict** : j'ajoute services, dépôts (repositories), adaptateurs quand le besoin est réel, toujours rangés dans la bonne couche.

## 3. Sens des dépendances

```mermaid
flowchart LR
    app[app : composition] --> view
    view --> controller
    controller --> model
    model --> core
    infra -. implémente les ports .-> model
    infra --> core
    subgraph feature["modules/&lt;feature&gt; (accès via index)"]
        view
        controller
        model
    end
```

- `view → controller → model → core`. Jamais l'inverse.
- `model` n'importe que `core` : aucune I/O, aucun framework.
- `infra` **implémente** les ports de `model`, jamais l'inverse.
- Un module n'en importe un autre **que via son `index`**. Pas d'import profond, pas de cycle.
- Outillage plutôt que discipline : `dependency-cruiser` / `eslint-plugin-boundaries` (TS), `import-linter` (Python), une crate par module ou `pub(crate)` (Rust). Les hooks `arch-guard` et `layer-guard` avertissent.

✅ `import { cancelBooking } from "@/modules/booking"`
❌ `import { applyRefundRule } from "@/modules/booking/model/refund"`
❌ `model/booking.rs` qui ouvre une connexion SQLite.

## 4. Desktop et séparation front / back

- Back-end quasi toujours en Rust (Node si besoin), front séparé, MVC des deux côtés.
- Le moteur tourne **sans UI** : chaque fonctionnalité est utilisable par tests ou CLI avant d'avoir un écran.
- Choix desktop (Tauri ou natif) : voir `stacks.md`.

## 5. Contrat d'API

Recommandé dès que front et back sont séparés : OpenAPI, schéma typé partagé, ou types générés (`ts-rs`, `specta`…). Le choix est libre, mais il est écrit dans un ADR et le contrat est figé en fin de phase 2.

## 6. ADR obligatoires et à jour

- Toute décision structurante (stack, découpage, persistance, contrat, dépendance majeure, abandon d'une règle du cadre) → `docs/adr/NNNN-titre.md` (gabarit `templates/adr.md.template`, skill `9chrk-adr`).
- Un ADR dit : contexte, décision, alternatives écartées, conséquences.
- **À jour** : quand une décision change, j'écris un nouvel ADR qui **remplace** l'ancien (statut « remplacé par NNNN ») ; je ne laisse jamais un ADR contredire le code.

✅ Passage de SQLite à Postgres → ADR 0007 « remplace 0002 ».
❌ Changer de base de données en silence, avec un ADR 0002 qui dit encore SQLite.
