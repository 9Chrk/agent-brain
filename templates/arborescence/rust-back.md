<!--
  Arborescence type — back-end / moteur Rust (workspace cargo, une crate par couche transverse,
  un module par fonctionnalité). Référence : rules/architecture.md.
  Placeholders : {{NOM_PROJET}} (nom du binaire / préfixe des crates), <feature> = nom de module en anglais.
-->

# Arborescence — back-end Rust

## Architecture

```mermaid
flowchart TB
    app["app — composition"]
    api["api — view HTTP (axum)"]
    cli["cli — view terminal (clap)"]
    subgraph engine["engine — le moteur"]
        direction TB
        ctrl["modules/‹feature›/controller"] --> model["modules/‹feature›/model"]
    end
    infra["infra — sqlx, reqwest, fs"]
    core["core — sans I/O"]
    app --> api & cli & infra
    api --> ctrl
    cli --> ctrl
    model --> core
    infra -. implémente les traits .-> model
```

## Fichiers

L’arbre ci-dessous décrit les fichiers ; il ne remplace pas le diagramme d’architecture (decisions-v2 § K).

```text
{{NOM_PROJET}}/
├── Cargo.toml                   # Workspace : membres, profils, lints partagés ([workspace.lints])
├── justfile                     # Vérification locale unique : just check
├── crates/
│   ├── core/                    # Noyau SANS I/O : types partagés, erreurs (thiserror), ids, temps injecté
│   │   └── src/lib.rs
│   ├── engine/                  # LE MOTEUR : toute la logique métier, testée à ≥ 90 %
│   │   └── src/
│   │       ├── lib.rs           # Réexporte uniquement les API publiques de chaque module
│   │       └── modules/
│   │           └── <feature>/   # 1 module = 1 capacité métier (tranche verticale)
│   │               ├── mod.rs           # API publique du module — seul point d’entrée (pub use)
│   │               ├── model/           # Entités, règles, invariants ; ports = traits (ex. BookingRepository)
│   │               │   ├── mod.rs
│   │               │   └── <entity>.rs
│   │               ├── controller/      # Cas d’usage : une fonction / struct par cas, reçoit les ports injectés
│   │               │   └── <use_case>.rs
│   │               └── tests.rs         # Tests unitaires model + cas d’usage avec faux ports
│   ├── infra/                   # Adaptateurs : implémente les traits de model (sqlx, reqwest, fs)
│   │   └── src/
│   │       ├── db/              # Dépôts SQL + migrations (avec rollback)
│   │       └── http_client/
│   ├── api/                     # VIEW HTTP : routes axum, DTO, sérialisation, erreurs → codes HTTP
│   │   └── src/routes/<feature>.rs
│   └── cli/                     # VIEW CLI : clap, rendu terminal ; valide le moteur sans UI (phase 3)
│       └── src/main.rs
├── app/                         # Composition : config validée au démarrage, câblage des ports, main
│   └── src/main.rs
├── tests/                       # Tests d’intégration bout en bout (engine + infra réelle)
└── docs/
    ├── plan/                    # a-faire, fait, progression, constats, phases
    ├── adr/                     # Décisions d’architecture
    └── api/openapi.yaml         # Contrat d’API figé en fin de phase 2
```

## Règles de dépendances

| Crate | Peut dépendre de | Jamais de |
| --- | --- | --- |
| `core` | stdlib, `thiserror`, `serde` | tout le reste |
| `engine` | `core` | `infra`, `api`, `cli`, tout I/O |
| `infra` | `core`, `engine` (traits) | `api`, `cli` |
| `api`, `cli` | `core`, `engine` | `infra` (injecté par `app`) |
| `app` | tout | — |

Entre modules du moteur : `use crate::modules::<autre>::{…}` uniquement via ce que `mod.rs` réexporte ; le reste est `pub(crate)` ou privé.
