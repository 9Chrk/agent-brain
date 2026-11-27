#!/bin/sh
# Installe les hooks Claude Code de Vault Keeper dans ~/.agents/hooks et affiche
# le bloc à fusionner dans ~/.claude/settings.json (le fichier n'est jamais modifié ici).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
dest="${AGENTS_HOME:-$HOME/.agents}/hooks"
mkdir -p "$dest"
for f in vk-capture.sh vk-guard.sh vk-session-start.sh post-tool-format.sh; do
  cp "$here/$f" "$dest/$f"
  chmod +x "$dest/$f"
done
command -v "${VK_BIN:-vk}" >/dev/null 2>&1 || echo "⚠ vk introuvable dans le PATH : 'just cli' puis copier target/release/vk dans ~/.local/bin" >&2
echo "Hooks copiés dans $dest."
echo "Remplacez les hooks lifecycle.sh / guard.py de ~/.claude/settings.json par :"
cat "$here/claude-settings.vk.json"
