#!/usr/bin/env bash
set -euo pipefail

for VAULT in "$HOME/Obsidian/AgentMemory" "$HOME/Obsidian/PersonalVault"; do
  if [ -d "$VAULT/.git" ]; then
    cd "$VAULT"
    git add -A
    if ! git diff --cached --quiet; then
      git commit -m "Auto-backup $(hostname -s) $(date '+%Y-%m-%d %H:%M')" >/dev/null 2>&1 || true
    fi
    git pull --rebase --autostash origin main >/dev/null 2>&1 || true
    git push origin main >/dev/null 2>&1 || true
  fi
done
