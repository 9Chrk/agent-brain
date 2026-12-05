#!/bin/sh
# Vérifie les hooks Claude Code et Codex de Synapse et affiche les gabarits à
# fusionner dans ~/.claude/settings.json et ~/.codex/hooks.json. Aucun fichier n'est modifié ici.
# Les hooks sont utilisés EN PLACE depuis ~/.agents/hooks/ (clone du dépôt agent-brain).
#   usage : sh install-sy-hooks.sh [--client claude|codex|all]
set -eu
here=$(cd "$(dirname "$0")" && pwd)
home="${AGENTS_HOME:-$HOME/.agents}"
dest="$home/hooks"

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

for f in sy-capture.sh sy-guard.sh sy-session-start.sh post-tool-format.sh; do
  [ -f "$dest/$f" ] || { echo "⚠ $dest/$f absent : mettre à jour le clone (git -C \"$home\" pull)" >&2; exit 1; }
done
for tpl in claude-settings.sy.json codex-hooks.sy.json; do
  [ -f "$here/$tpl" ] || { echo "⚠ gabarit absent : $here/$tpl" >&2; exit 1; }
done
[ "$here" = "$(cd "$dest" && pwd)" ] || echo "ℹ lancé depuis $here ; les blocs ci-dessous visent $dest" >&2
command -v "${SY_BIN:-sy}" >/dev/null 2>&1 || echo "⚠ sy introuvable dans le PATH : dans le dépôt synapse, 'just cli' puis copier target/release/sy dans ~/.local/bin" >&2

if [ "$client" = "all" ] || [ "$client" = "claude" ]; then
  echo "=== Claude Code (~/.claude/settings.json — gabarit : claude-settings.sy.json) ==="
  echo "Remplacez vos anciennes entrées de hooks par le bloc suivant :"
  cat "$here/claude-settings.sy.json"
fi

if [ "$client" = "all" ] || [ "$client" = "codex" ]; then
  [ "$client" = "all" ] && echo ""
  echo "=== Codex (~/.codex/hooks.json — gabarit : codex-hooks.sy.json) ==="
  echo "Fusionnez le bloc suivant dans ~/.codex/hooks.json :"
  cat "$here/codex-hooks.sy.json"
fi

