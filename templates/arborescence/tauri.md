<!--
  Arborescence type — application desktop Tauri 2 : moteur Rust + front React.
  Pour un projet exigeant en performance, préférer un front natif (egui, Slint) : voir rules/stacks.md.
  Référence : rules/architecture.md. Placeholders : {{NOM_PROJET}}, <feature> = module en anglais.
-->

# Arborescence — desktop Tauri

## Architecture

```mermaid
flowchart LR
    subgraph front["front/ — React"]
        fv["view"] --> fc["controller (hooks)"] --> ipc["infra/ipc"]
    end
    subgraph shell["src-tauri — sans logique métier"]
        cmd["commands/‹feature›.rs"]
        ev["events.rs"]
    end
    subgraph crates["crates/"]
        engine["engine"] --> core["core"]
        infra["infra"]
        cli["cli"]
    end
    ipc --> cmd --> engine
    cli --> engine
    infra -. implémente les ports .-> engine
    engine -. événements .-> ev -.-> fc
```

## Fichiers

L’arbre ci-dessous décrit les fichiers ; il ne remplace pas le diagramme d’architecture (decisions-v2 § K).

```text
{{NOM_PROJET}}/
├── justfile                     # check = back + front ; dev = pnpm tauri dev
├── Cargo.toml                   # Workspace : crates/* + src-tauri
├── crates/
│   ├── core/                    # Noyau SANS I/O partagé
│   ├── engine/                  # LE MOTEUR : modules/<feature>/{model,controller}, ≥ 90 % de couverture
│   ├── infra/                   # Adaptateurs : SQLite, fichiers, réseau, keychain
│   └── cli/                     # VIEW CLI : exerce tout le moteur sans fenêtre (phase 3)
├── src-tauri/                   # VIEW IPC + composition, AUCUNE logique métier
│   ├── tauri.conf.json          # Fenêtres, permissions (capabilities) minimales
│   ├── capabilities/            # Permissions par fenêtre
│   └── src/
│       ├── main.rs              # Câblage : config, ports infra → moteur, état partagé
│       ├── commands/            # Une commande #[tauri::command] par cas d’usage, mince
│       │   └── <feature>.rs     # Désérialise → appelle engine → sérialise ; erreurs typées
│       └── events.rs            # Événements moteur → front (progression, notifications)
├── front/                       # Front React (voir react-front.md)
│   └── src/
│       ├── infra/ipc/           # Client IPC typé (types générés par specta / ts-rs)
│       └── modules/<feature>/   # model / controller (hooks qui appellent ipc) / view
└── docs/
    ├── plan/  adr/
    ├── design/                  # DA.md, tokens.json, maquettes/
    └── screenshots/             # Captures headless des écrans
```

## Flux d’une commande

```mermaid
sequenceDiagram
    participant V as view (React)
    participant H as controller (hook)
    participant I as infra/ipc
    participant C as commands/‹feature›.rs
    participant E as engine::modules::‹feature›
    V->>H: action utilisateur
    H->>I: appel typé
    I->>C: invoke
    C->>E: cas d’usage
    E-->>C: résultat
    C-->>I: réponse sérialisée
    I-->>H: données
    E-)H: événement via events.rs
    H-->>V: rendu « après »
```

Règle clé : supprimer `src-tauri/` et `front/` ne doit rien casser dans `crates/` ; le moteur se teste et s’utilise par `cli/`.
