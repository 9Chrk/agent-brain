# legacy — ancien pipeline Python `kb` (déprécié, gelé)

Ne reçoit plus d'évolution : remplacé par Vault Keeper (`../vault-keeper/`). Correspondance fonction par
fonction et recette de validation : `../vault-keeper/docs/architecture/MIGRATION-KB.md`. Supprimé après la
recette §5 (phase 3 de l'ADR dépôt 0001).

| Contenu | Rôle |
|---|---|
| `kb/` | paquet Python : capture des sessions, ingestion, jardinage, recherche, `config.json` |
| `bin/kb` | wrapper CLI (`cd ~/.agents && python3 -m kb …`) |
| `hooks/lifecycle.sh`, `guard.py`, `post_tool_format.py` | hooks Claude Code / Codex actuels |
| `hooks/watch_courses.py`, `auto_obsidian.py`, `git_backup_vaults.sh`, `import_chatgpt.py` | jobs launchd et utilitaires |

## Comment il tourne encore
| Déclencheur | Chemin appelé (lien de compat → ce dossier) |
|---|---|
| `~/.claude/settings.json`, `~/.codex/hooks.json` | `~/.agents/hooks/lifecycle.sh <Event>`, `~/.agents/hooks/post_tool_format.py` |
| launchd gitbackup / gardener / courses | `~/.agents/hooks/git_backup_vaults.sh`, `auto_obsidian.py garden`, `watch_courses.py` |
| launchd ingest | `~/.agents/bin/kb ingest` |

Le paquet est importé depuis `~/.agents/kb/` (`python3 -m kb` lancé dans `~/.agents`) : ce dossier contient
des liens fichier par fichier vers `legacy/kb/`. Comme `vaultlib.KB_DIR` ne résout pas les liens, l'état reste
dans `~/.agents/kb/state/` et `~/.agents/kb/runtime/` (ignorés par git).
**Ne jamais remplacer `kb/` ou `hooks/` à la racine par un lien de dossier** : `git pull` effacerait cet état.
Ne pas changer `cd ~/.agents` en `cd ~/.agents/legacy` dans les scripts : cela créerait une seconde file.

Tests : `cd legacy && HOME=$(mktemp -d) python3 -m unittest discover -s kb/tests`
(`TestOllamaLive` exige Ollama ; l'état de test va dans `legacy/kb/state/`, ignoré).
