#!/bin/sh
# Point d'entrée d'agent-brain sur une machine, même vierge : récupère le dépôt si besoin,
# puis lance le questionnaire `brain setup`. Les options sont transmises à brain
# (--yes, --dry-run, --profile FICHIER, --force, --no-hooks).
#
#   depuis un clone       : sh ~/.agents/install.sh
#   sans rien d'installé  : curl -fsSL https://raw.githubusercontent.com/9Chrk/agent-brain/main/install.sh | sh
set -eu
REPO="${AGENT_BRAIN_REPO:-https://github.com/9Chrk/agent-brain.git}"
DEST="${AGENTS_HOME:-$HOME/.agents}"

here=""
case "$0" in */install.sh | install.sh) here=$(cd "$(dirname "$0")" && pwd) ;; esac

if [ -n "$here" ] && [ -x "$here/brain" ]; then
  root=$here
elif [ -x "$DEST/brain" ]; then
  root=$DEST
else
  command -v git >/dev/null 2>&1 || { echo "✗ git est nécessaire (macOS : xcode-select --install ; Debian/Ubuntu : sudo apt install git)" >&2; exit 1; }
  if [ -e "$DEST" ]; then
    echo "✗ $DEST existe mais ne contient pas agent-brain : déplace-le ou choisis un autre dossier avec AGENTS_HOME=..." >&2
    exit 1
  fi
  git clone --depth 1 "$REPO" "$DEST"
  root=$DEST
fi

AGENTS_HOME=$root exec sh "$root/brain" setup "$@"
