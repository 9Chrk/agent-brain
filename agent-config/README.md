# agent-config — config partagée des agents de code

Tout ce qui configure Claude Code et Codex sur la machine (via le clone `~/.agents`).
Aucun code de Vault Keeper ici : les hooks `vk-*.sh` ne font qu'appeler la CLI `vk`.

| Fichier | Rôle | Branché via |
|---|---|---|
| `AGENTS.md` | **charte globale, source unique** | `~/.claude/CLAUDE.md`, `~/.codex/AGENTS.md` (liens) |
| `rules/subagent-model-routing.md` | routage des sous-agents par niveau | `~/.agents/rules` (lien racine), agents installés par `codex-better-subagents` |
| `templates/AGENTS.md.template` | modèle d'`AGENTS.md` de projet (charte §6) | la charte |
| `hooks/vk-session-start.sh`, `vk-guard.sh`, `vk-capture.sh` | hooks Claude Code → `vk` | `~/.claude/settings.json` (bloc `claude-settings.vk.json`) |
| `hooks/post-tool-format.sh` | formatage ruff / prettier après Edit/Write | idem |
| `hooks/install-vk-hooks.sh`, `hooks/claude-settings.vk.json` | vérifie et affiche le bloc à fusionner | à la main |
| `bootstrap.py` | nouvelle machine : liens charte / skills et clones des coffres | à la main |
| `migrate-layout.sh` | machine existante : remise à niveau après la réorganisation (dry-run par défaut) | à la main |

**Skills** : `../skills/` et `../.skill-lock.json` restent à la racine : c'est l'emplacement standard
`~/.agents/skills` de l'outil `skills` (`npx skills …`) et la cible de `~/.claude/skills`. Ne pas les déplacer.

Pour ajouter les serveurs MCP Obsidian, passer `--mcp-version X.Y.Z` à `bootstrap.py`
avec une version exacte choisie de `mcp-obsidian` et Python 3.11 ou plus récent.
Le script conserve les serveurs existants et sauvegarde les fichiers qu'il modifie.

**Attention** : modifier `AGENTS.md` change le comportement de tous les agents sur toutes les machines au
prochain `git pull` de `~/.agents`. Commit séparé, message explicite.

Hooks actifs aujourd'hui : encore ceux du legacy (`~/.agents/hooks/lifecycle.sh`) jusqu'à la bascule décrite
dans `vault-keeper/docs/architecture/MIGRATION-KB.md` §5.
