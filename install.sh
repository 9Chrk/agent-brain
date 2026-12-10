#!/bin/sh
# Point d'entrée d'agent-brain sur une machine, même vierge : récupère le dépôt si besoin,
# puis lance le questionnaire `brain setup`. --repo URL choisit le dépôt à cloner (ton fork) ;
# les autres options sont transmises à brain (--yes, --dry-run, --profile FICHIER, --force, --no-hooks).
# Le clone garde tout l'historique : brain upgrade peut ensuite fusionner upstream/main.
#
#   depuis un clone       : sh ~/.agents/install.sh
#   sans rien d'installé  : curl -fsSL https://raw.githubusercontent.com/9Chrk/agent-brain/main/install.sh | sh
#   depuis ton fork       : curl -fsSL …/install.sh | sh -s -- --repo https://github.com/<toi>/agent-brain.git
set -eu
REPO="${AGENT_BRAIN_REPO:-https://github.com/9Chrk/agent-brain.git}"
DEST="${AGENTS_HOME:-$HOME/.agents}"

# --repo URL (ou --repo=URL) est consommé ici ; le reste part tel quel vers brain.
_n=$#
while [ "$_n" -gt 0 ]; do
  _a=$1
  shift
  _n=$((_n - 1))
  case "$_a" in
    --repo)
      [ "$_n" -gt 0 ] || { echo "✗ --repo attend une URL de dépôt git" >&2; exit 1; }
      REPO=$1
      shift
      _n=$((_n - 1))
      ;;
    --repo=*) REPO=${_a#--repo=} ;;
    *) set -- "$@" "$_a" ;;
  esac
done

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
  git clone "$REPO" "$DEST"
  root=$DEST
fi

AGENTS_HOME=$root exec sh "$root/brain" setup "$@"
