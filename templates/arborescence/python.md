<!--
  Arborescence type — projet Python (parties simples, scripts outillés, petits services).
  Outils : venv + pip, ruff, mypy --strict, pytest ; jamais uv. Frontières : import-linter.
  Référence : rules/architecture.md. Placeholders : {{PAQUET}} (nom du paquet), <feature> = module en anglais.
-->

# Arborescence — Python

## Architecture

```mermaid
flowchart TB
    app["app — config, __main__"]
    subgraph modules["modules/‹feature› — le moteur"]
        direction TB
        view["view.py"] --> controller["controller.py"] --> model["model.py — Protocol"]
    end
    infra["infra — sqlite3, httpx"]
    core["core — sans I/O"]
    app --> view
    app --> infra
    model --> core
    infra -. implémente les Protocol .-> model
```

## Fichiers

L’arbre ci-dessous décrit les fichiers ; il ne remplace pas le diagramme d’architecture (decisions-v2 § K).

```text
{{PAQUET}}/
├── pyproject.toml               # Métadonnées, extras [dev], config ruff / mypy / pytest / import-linter
├── justfile                     # Vérification locale unique : just check
├── src/
│   └── {{PAQUET}}/
│       ├── __init__.py          # Version, rien d’autre
│       ├── core/                # Noyau SANS I/O : types (dataclasses), erreurs, utilitaires purs
│       ├── modules/             # LE MOTEUR, couverture ≥ 90 %
│       │   └── <feature>/       # 1 module = 1 capacité métier
│       │       ├── __init__.py  # API publique du module — seul point d’entrée (__all__)
│       │       ├── model.py     # Entités, règles ; ports = typing.Protocol
│       │       ├── controller.py    # Cas d’usage, ports injectés
│       │       └── view.py      # Sérialisation / rendu (CLI, JSON) — optionnel
│       ├── infra/               # Adaptateurs : implémentent les Protocol (sqlite3, httpx, fichiers)
│       └── app/
│           ├── config.py        # Configuration validée au démarrage (variables d’environnement)
│           └── __main__.py      # Point d’entrée : câblage + CLI (argparse / typer)
└── tests/
    ├── modules/<feature>/       # Tests unitaires du moteur avec faux ports
    └── integration/             # Tests avec infra réelle (base temporaire)
```

## Règles de dépendances (import-linter)

```toml
[tool.importlinter]
root_package = "{{PAQUET}}"

[[tool.importlinter.contracts]]
name = "Couches"
type = "layers"
layers = ["{{PAQUET}}.app", "{{PAQUET}}.infra", "{{PAQUET}}.modules", "{{PAQUET}}.core"]

[[tool.importlinter.contracts]]
name = "Le moteur ne fait aucune I/O"
type = "forbidden"
source_modules = ["{{PAQUET}}.modules", "{{PAQUET}}.core"]
forbidden_modules = ["{{PAQUET}}.infra", "sqlite3", "httpx", "requests"]
```

Un module n’en importe un autre que par son `__init__` (`from {{PAQUET}}.modules.booking import cancel_booking`).
