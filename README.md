# agent-brain

Configuration partagée des agents de code (Claude Code, Codex) **et** mémoire Obsidian
entretenue automatiquement. Un seul système s'occupe des coffres : **Vault Keeper**.

| Dossier | Rôle |
|---|---|
| [`vault-keeper/`](vault-keeper/) | **Vault Keeper** : app desktop + CLI `vk` (Rust). Ingestion, capture des sessions d'agents, recherche, jardinage, sauvegarde git des coffres. |
| [`hooks/`](hooks/) | Hooks Claude Code : petits scripts shell qui appellent `vk` (`vk-capture.sh`, `vk-guard.sh`, `vk-session-start.sh`) + formatage de code. |
| `AGENTS.md`, `rules/`, `skills/`, `templates/` | Règles et compétences communes des agents. |
| [`docs/obsidian-maintainer/`](docs/obsidian-maintainer/) | Architecture de référence de Vault Keeper. |
| `kb/`, `hooks/*.py`, `bin/kb`, `bootstrap.py` | ⚠️ **Déprécié** — ancien pipeline Python, conservé jusqu'à validation de la parité (voir plus bas). |

## Démarrer

```bash
cd vault-keeper
just setup && just cli                     # binaire target/release/vk (copier dans ~/.local/bin)
vk import-kb-config ~/.agents/kb/config.json --dry-run   # relire, puis sans --dry-run
vk daemon                                  # ou lancer l'app : just dev / installeur
sh ../hooks/install-vk-hooks.sh            # hooks Claude Code → vk
```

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

`kb/`, `hooks/guard.py`, `hooks/lifecycle.sh`, `hooks/watch_courses.py`,
`hooks/git_backup_vaults.sh`, `hooks/auto_obsidian.py`, `hooks/import_chatgpt.py`,
`hooks/post_tool_format.py`, `bin/kb` et les jobs launchd ne reçoivent plus d'évolution.
Correspondance fonction par fonction, changements de comportement et recette de
validation : [`vault-keeper/docs/architecture/MIGRATION-KB.md`](vault-keeper/docs/architecture/MIGRATION-KB.md).
Ils seront supprimés après validation de la parité sur la machine de l'utilisateur.
