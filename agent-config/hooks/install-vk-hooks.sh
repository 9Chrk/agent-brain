#!/bin/sh
# Vérifie les hooks Claude Code de Vault Keeper et affiche le bloc à fusionner dans
# ~/.claude/settings.json (et ~/.codex/hooks.json). Aucun fichier n'est modifié ici.
# Les hooks sont utilisés EN PLACE depuis ~/.agents/agent-config/hooks/ (clone du dépôt).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
home="${AGENTS_HOME:-$HOME/.agents}"
dest="$home/agent-config/hooks"
for f in vk-capture.sh vk-guard.sh vk-session-start.sh post-tool-format.sh; do
  [ -f "$dest/$f" ] || { echo "⚠ $dest/$f absent : mettre à jour le clone (git -C \"$home\" pull) puis agent-config/migrate-layout.sh" >&2; exit 1; }
done
[ "$here" = "$(cd "$dest" && pwd)" ] || echo "ℹ lancé depuis $here ; le bloc ci-dessous vise $dest" >&2
command -v "${VK_BIN:-vk}" >/dev/null 2>&1 || echo "⚠ vk introuvable dans le PATH : 'just cli' puis copier target/release/vk dans ~/.local/bin" >&2
echo "Remplacez les entrées lifecycle.sh / post_tool_format.py de ~/.claude/settings.json par le bloc suivant"
echo "(pour ~/.codex/hooks.json, conservez le même appel aux scripts vk-*.sh en adaptant l'enveloppe JSON à votre version de Codex) :"
cat "$here/claude-settings.vk.json"

