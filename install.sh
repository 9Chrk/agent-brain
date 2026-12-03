#!/bin/sh
# Installe agent-brain sur une machine : relie la charte et les skills à Claude Code et Codex,
# puis clone les coffres Obsidian absents. Idempotent : ne remplace jamais un fichier existant.
#   usage : sh ~/.agents/install.sh
set -eu
AGENTS="${AGENTS_HOME:-$HOME/.agents}"
OBSIDIAN="${OBSIDIAN_HOME:-$HOME/Obsidian}"
GITHUB_USER="${GITHUB_USER:-9Chrk}"

link() { # link <cible> <lien>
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

for pair in AgentMemory:agent-memory-vault PersonalVault:personal-vault; do
  name=${pair%%:*}
  repo=${pair#*:}
  if [ -d "$OBSIDIAN/$name" ]; then
    echo "· coffre $name déjà présent"
  else
    git clone "https://github.com/$GITHUB_USER/$repo.git" "$OBSIDIAN/$name" && echo "✓ coffre $name cloné"
  fi
done
mkdir -p "$OBSIDIAN/ULBVault"

echo ""
echo "Étape suivante : installer Synapse (github.com/$GITHUB_USER/synapse), puis brancher les hooks :"
echo "  sh $AGENTS/hooks/install-vk-hooks.sh"
