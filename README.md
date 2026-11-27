# agent-brain

Ce dépôt est cloné tel quel en **`~/.agents`**. Il contient trois choses distinctes, chacune dans sa zone.

| Zone | C'est quoi | Porte d'entrée |
|---|---|---|
| [`vault-keeper/`](vault-keeper/) | **L'app** Vault Keeper : app desktop + CLI `vk` (Rust, Tauri, React). Ingestion vers les coffres Obsidian, capture des sessions d'agents, recherche, jardinage, sauvegarde git. | [`README`](vault-keeper/README.md) · [`AGENTS.md`](vault-keeper/AGENTS.md) |
| [`agent-config/`](agent-config/) | **La config de tes agents de code** (Claude Code, Codex) : charte globale, règles, modèles, hooks, installeurs. Aucun code de l'app. | [`README`](agent-config/README.md) |
| [`legacy/`](legacy/) | **L'ancien pipeline Python `kb`**, déprécié et gelé, encore branché jusqu'à la validation de la parité. | [`README`](legacy/README.md) |
| [`docs/`](docs/) | Décisions de niveau dépôt. La doc de l'app est dans `vault-keeper/docs/`. | [`adr/`](docs/adr/) |

## Qui fait quoi

```
  Claude Code / Codex  (~/.claude, ~/.codex)
        │  lisent la charte, les skills, déclenchent les hooks
        ▼
  ┌─ agent-config/ ──────────┐   hooks vk-*.sh    ┌─ vault-keeper/ ───────┐
  │ charte, rules, templates │ ────────────────►  │ CLI `vk` + app        │──► coffres Obsidian
  │ hooks, bootstrap         │                    │ (Rust / Tauri / React)│
  └──────────────────────────┘                    └───────────────────────┘
        │  encore branché aujourd'hui (liens kb/, hooks/, bin)
        ▼
  ┌─ legacy/ ────────────────┐
  │ pipeline Python `kb`     │ ──► mêmes coffres (déprécié, sera supprimé)
  └──────────────────────────┘
  skills/ + .skill-lock.json : restent à la racine (outil `skills`, zone agent-config)
```

## Ce qui reste à la racine, et pourquoi

| Entrée | Nature | Pourquoi | Jusqu'à |
|---|---|---|---|
| `skills/`, `.skill-lock.json` | vrais fichiers (zone agents) | emplacement standard `~/.agents/skills` (outil `skills`, `~/.claude/skills`) | toujours |
| `rules` → `agent-config/rules` | lien | `codex-better-subagents` installe `~/.agents/rules/…` | toujours |
| `AGENTS.md` → `agent-config/AGENTS.md` | lien | `~/.claude/CLAUDE.md` et `~/.codex/AGENTS.md` pointaient ici | phase 2 : devient la carte du dépôt |
| `templates` → `agent-config/templates` | lien | ancien chemin de la charte | phase 2 |
| `kb/`, `hooks/` | dossiers de liens vers `legacy/` | `settings.json`, `~/.codex/hooks.json`, launchd ; l'état d'exécution du Python reste ici | suppression du Python |
| `bin` → `legacy/bin` | lien | job launchd d'ingestion | suppression du Python |

N'édite jamais un lien : édite sa cible. Détails : [ADR dépôt 0001](docs/adr/0001-separation-app-agents-legacy.md).

## « agents » : trois sens

- `agent-config/` **configure** tes agents de code.
- le crate `vault-keeper/crates/vk-agents` : l'app **lance** des agents CLI (claude, codex, gemini…) comme moteurs LLM, dans un bac à sable (seul crate à créer des sous-process : aussi OCR, whisper, git).
- `~/.agents` : l'endroit où ce dépôt est cloné.

## Démarrer

```bash
cd vault-keeper
just setup && just cli                                          # binaire target/release/vk (copier dans ~/.local/bin)
vk import-kb-config ~/.agents/legacy/kb/config.json --dry-run   # relire, puis sans --dry-run
vk daemon                                                       # ou l'app : just dev / installeur
sh ../agent-config/hooks/install-vk-hooks.sh                    # bloc de hooks Claude Code → vk
```

Nouvelle machine : `python3 ~/.agents/agent-config/bootstrap.py`. Machine existante après la réorganisation :
`sh agent-config/migrate-layout.sh` (dry-run) puis `--apply`, lancé depuis un checkout qui contient déjà le script
(il agit sur `~/.agents`, ou `AGENTS_HOME`, et y fait le `git pull` lui-même).

Détails : [`vault-keeper/INSTALL.md`](vault-keeper/INSTALL.md) (section « Hooks Claude Code »).

## Ce que fait Vault Keeper (à la place des scripts)

| Besoin | Commande |
|---|---|
| Capturer faits durables et récaps des sessions d'agents | hooks `Stop` / `PreCompact` / `SessionEnd` → `vk capture --hook` |
| Bloquer `.env`, clés privées, commandes destructives | hook `PreToolUse` → `vk guard` |
| Ingérer un dépôt de fichiers / un export ChatGPT | dossiers surveillés, `vk add <fichier>` |
| Synchroniser les cours (fiches + MOC, `kb_lock` respecté) | dossier surveillé `mirror = true`, `vk sync <watcher>` |
| Chercher dans les coffres | `vk search "<mots-clés>"` |
| Liens, couleurs du graphe, rapport qualité | `vk garden`, `vk lint` |
| Sauvegarde git des coffres | `vk backup` (push si `git_push = true`) |

Une seule configuration : `profile.toml` de Vault Keeper (`vk profile show`).

## Ancien pipeline Python (déprécié)

Voir [`legacy/README.md`](legacy/README.md) et
[`vault-keeper/docs/architecture/MIGRATION-KB.md`](vault-keeper/docs/architecture/MIGRATION-KB.md).
