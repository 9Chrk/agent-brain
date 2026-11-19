#!/usr/bin/env bash
# Sauvegarde git horaire des coffres (launchd com.jawad.obsidian.gitbackup).
# - Inclut tout coffre qui est un dépôt git (AgentMemory, PersonalVault, ULBVault si initialisé).
# - Journalise les erreurs dans ~/.agents/logs/gitbackup.log au lieu de les taire.
# - Ne pousse que si un remote 'origin' existe ; jamais de --force.
set -uo pipefail
LOG="$HOME/.agents/logs/gitbackup.log"
mkdir -p "$(dirname "$LOG")"
exec 9>"$HOME/.agents/kb/state/gitbackup.lock"
flock -n 9 2>/dev/null || true   # flock absent sur macOS : best effort

for VAULT in "$HOME/Obsidian/AgentMemory" "$HOME/Obsidian/PersonalVault" "$HOME/Obsidian/ULBVault"; do
  [ -d "$VAULT/.git" ] || continue
  cd "$VAULT" || continue
  NAME=$(basename "$VAULT")
  git add -A >>"$LOG" 2>&1
  if ! git diff --cached --quiet; then
    N=$(git diff --cached --name-only | wc -l | tr -d ' ')
    git commit -q -m "Auto-backup $(hostname -s) $(date '+%Y-%m-%d %H:%M') ($N fichiers)" >>"$LOG" 2>&1 \
      || echo "$(date '+%F %T') [$NAME] échec commit" >>"$LOG"
  fi
  if git remote get-url origin >/dev/null 2>&1; then
    BRANCH=$(git rev-parse --abbrev-ref HEAD)
    git pull -q --rebase --autostash origin "$BRANCH" >>"$LOG" 2>&1 \
      || { echo "$(date '+%F %T') [$NAME] échec pull --rebase (conflit ?) — push annulé" >>"$LOG"; git rebase --abort >/dev/null 2>&1; continue; }
    git push -q origin "$BRANCH" >>"$LOG" 2>&1 || echo "$(date '+%F %T') [$NAME] échec push" >>"$LOG"
  fi
done
