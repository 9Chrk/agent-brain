#!/bin/sh
# Vérifie les hooks Claude Code et Codex de Vault Keeper et affiche les gabarits à
# fusionner dans ~/.claude/settings.json et ~/.codex/hooks.json. Aucun fichier n'est modifié ici.
# Les hooks sont utilisés EN PLACE depuis ~/.agents/agent-config/hooks/ (clone du dépôt).
#   usage : sh install-vk-hooks.sh [--client claude|codex|all]
set -eu
here=$(cd "$(dirname "$0")" && pwd)
home="${AGENTS_HOME:-$HOME/.agents}"
dest="$home/agent-config/hooks"

client="all"
while [ $# -gt 0 ]; do
  case "$1" in
    --client)
      [ $# -ge 2 ] || { echo "✗ --client attend claude, codex ou all" >&2; exit 1; }
      client="$2"
      shift 2
      ;;
    --client=*)
      client="${1#--client=}"
      shift
      ;;
    *)
      echo "✗ argument inconnu : $1 (usage : $0 [--client claude|codex|all])" >&2
      exit 1
      ;;
  esac
done

case "$client" in
  claude|codex|all) ;;
  *) echo "✗ client inconnu : $client (attendu : claude, codex ou all)" >&2; exit 1 ;;
esac

for f in vk-capture.sh vk-guard.sh vk-session-start.sh post-tool-format.sh; do
  [ -f "$dest/$f" ] || { echo "⚠ $dest/$f absent : mettre à jour le clone (git -C \"$home\" pull) puis agent-config/migrate-layout.sh" >&2; exit 1; }
done
for tpl in claude-settings.vk.json codex-hooks.vk.json; do
  [ -f "$here/$tpl" ] || { echo "⚠ gabarit absent : $here/$tpl" >&2; exit 1; }
done
[ "$here" = "$(cd "$dest" && pwd)" ] || echo "ℹ lancé depuis $here ; les blocs ci-dessous visent $dest" >&2
command -v "${VK_BIN:-vk}" >/dev/null 2>&1 || echo "⚠ vk introuvable dans le PATH : 'just cli' puis copier target/release/vk dans ~/.local/bin" >&2

if [ "$client" = "all" ] || [ "$client" = "claude" ]; then
  echo "=== Claude Code (~/.claude/settings.json — gabarit : claude-settings.vk.json) ==="
  echo "Remplacez les entrées lifecycle.sh / post_tool_format.py par le bloc suivant :"
  cat "$here/claude-settings.vk.json"
fi

if [ "$client" = "all" ] || [ "$client" = "codex" ]; then
  [ "$client" = "all" ] && echo ""
  echo "=== Codex (~/.codex/hooks.json — gabarit : codex-hooks.vk.json) ==="
  echo "Fusionnez le bloc suivant dans ~/.codex/hooks.json :"
  cat "$here/codex-hooks.vk.json"
fi

