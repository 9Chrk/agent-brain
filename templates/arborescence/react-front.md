<!--
  Arborescence type — front React + TypeScript + Tailwind + shadcn/ui (Vite).
  Référence : rules/architecture.md. Frontières vérifiées par eslint-plugin-boundaries.
  Placeholders : {{NOM_PROJET}}, <feature> = nom de module en anglais (kebab-case).
-->

# Arborescence — front React

## Architecture

```mermaid
flowchart TB
    app["app — routes, providers"]
    subgraph feature["modules/‹feature›"]
        direction TB
        view["view — composants, pages"] --> controller["controller — hooks, état"] --> model["model — types, schémas zod"]
    end
    design["design — tokens, ui/"]
    api["infra/api — client typé"]
    core["core — sans I/O"]
    app --> view
    view --> design
    controller --> api
    model --> core
```

## Fichiers

L’arbre ci-dessous décrit les fichiers ; il ne remplace pas le diagramme d’architecture (decisions-v2 § K).

```text
front/
├── package.json                 # Scripts : dev, build ; pnpm
├── justfile                     # Vérification locale unique : just check
├── vite.config.ts
├── tsconfig.json                # strict: true, alias @/ → src/
├── eslint.config.js             # Règles de frontières : view → controller → model, imports via index.ts
├── tailwind.config.ts           # Lit les tokens générés : aucune valeur en dur
└── src/
    ├── core/                    # Noyau SANS I/O : types partagés, erreurs, formatage pur
    ├── design/                  # Tokens et primitives visuelles
    │   ├── tokens.css           # Variables CSS générées depuis docs/design/tokens.json (thèmes)
    │   └── ui/                  # Composants shadcn/ui RETRAVAILLÉS selon la DA, tous états
    ├── modules/
    │   └── <feature>/           # 1 module = 1 capacité métier (tranche verticale)
    │       ├── index.ts         # API publique du module — seul point d’entrée
    │       ├── model/           # Types du domaine côté front, schémas zod, règles d’affichage pures
    │       ├── controller/      # Hooks (useBookings…) : état, appels API, cache (TanStack Query)
    │       ├── view/            # Composants et pages : rendu seulement, aucune requête directe
    │       │   ├── <Feature>Page.tsx
    │       │   └── <Feature>List.tsx
    │       └── <feature>.test.tsx   # Tests vitest + Testing Library
    ├── infra/
    │   └── api/                 # Client HTTP typé, généré depuis le contrat (openapi-typescript)
    ├── app/                     # Composition : routes, providers, layout, point d’entrée main.tsx
    └── test/                    # Utilitaires de test partagés
```

## Règles de dépendances

| Dossier | Peut importer | Jamais |
| --- | --- | --- |
| `core` | rien du projet | tout le reste |
| `design` | `core` | `modules`, `infra` |
| `modules/*/model` | `core` | `controller`, `view`, `infra`, React |
| `modules/*/controller` | `model`, `core`, `infra` | `view` |
| `modules/*/view` | `controller`, `model`, `design`, `core` | `infra` (passer par le controller) |
| `modules/a` | `@/modules/b` (son `index.ts`) | `@/modules/b/model/x` (import profond) |
| `app` | tout | — |
