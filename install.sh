#!/bin/sh
# Installe agent-brain sur une machine : relie la charte et les skills à Claude Code et Codex,
# clone les coffres Obsidian absents, puis fusionne les hooks dans ~/.claude/settings.json et
# ~/.codex/hooks.json (sauvegarde avant écriture). Idempotent : relancer ne change rien.
#   usage : sh ~/.agents/install.sh [--dry-run] [--no-hooks]
# Réservé à un humain : le hook self-protect empêche un agent de lancer la fusion des hooks.
set -eu
HOOKS_MODE="--apply"
for arg in "$@"; do
  case "$arg" in
    --dry-run) HOOKS_MODE="--dry-run" ;;
    --no-hooks) HOOKS_MODE="" ;;
    *) echo "✗ argument inconnu : $arg (usage : $0 [--dry-run] [--no-hooks])" >&2; exit 1 ;;
  esac
done
AGENTS="${AGENTS_HOME:-$HOME/.agents}"
OBSIDIAN="${OBSIDIAN_HOME:-$HOME/Obsidian}"
GITHUB_USER="${GITHUB_USER:-9Chrk}"

# link : crée le lien symbolique <lien> → <cible> s'il n'existe rien à cet endroit.
link() {
  if [ "$HOOKS_MODE" = "--dry-run" ]; then
    echo "· (aperçu) $2 → $1"
    return 0
  fi
  if [ -e "$2" ] || [ -L "$2" ]; then
    echo "· $2 existe déjà, laissé tel quel"
  else
    mkdir -p "$(dirname "$2")"
    ln -s "$1" "$2" && echo "✓ $2 → $1"
  fi
}

link "$AGENTS/AGENTS.md" "$HOME/.claude/CLAUDE.md"
link "$AGENTS/AGENTS.md" "$HOME/.codex/AGENTS.md"
link "$AGENTS/skills" "$HOME/.claude/skills"
link "$AGENTS/skills" "$HOME/.codex/skills"

for pair in AgentVault:agent-memory-vault PersonalVault:personal-vault; do
  name=${pair%%:*}
  repo=${pair#*:}
  if [ -d "$OBSIDIAN/$name" ]; then
    echo "· coffre $name déjà présent"
  elif [ "$HOOKS_MODE" = "--dry-run" ]; then
    echo "· (aperçu) clonage du coffre $name"
  else
    git clone "https://github.com/$GITHUB_USER/$repo.git" "$OBSIDIAN/$name" && echo "✓ coffre $name cloné"
  fi
done
[ "$HOOKS_MODE" = "--dry-run" ] || mkdir -p "$OBSIDIAN/ULBVault"

echo ""
if [ -z "$HOOKS_MODE" ]; then
  echo "Hooks non branchés (--no-hooks). Plus tard : sh $AGENTS/hooks/install-sy-hooks.sh --apply"
else
  sh "$AGENTS/hooks/install-sy-hooks.sh" "$HOOKS_MODE"
fi
command -v sy >/dev/null 2>&1 ||
  echo "Étape suivante : installer Synapse (github.com/$GITHUB_USER/synapse) pour la capture et sy-guard."
