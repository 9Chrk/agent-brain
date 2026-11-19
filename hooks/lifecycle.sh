#!/usr/bin/env bash
# Hooks de cycle de vie Claude Code (et compatibles Codex).
#   PreToolUse   → guard.py (bloque secrets / commandes destructives)
#   SessionStart → contexte : fichiers de suivi du projet + index mémoire + état du pipeline kb
#   Stop / PreCompact / SessionEnd → capture automatique vers Obsidian (worker détaché, retour immédiat)
set -uo pipefail

EVENT="${1:-SessionStart}"
AGENTS="$HOME/.agents"
VAULT_INDEX="$HOME/Obsidian/AgentMemory/00-Index/MEMORY.md"
PY=/usr/bin/python3
mkdir -p "$AGENTS/logs"

# Le claude headless lancé par la capture ne doit jamais redéclencher la capture
if [ -n "${KB_CAPTURE_CHILD:-}" ]; then
  [ "$EVENT" = "PreToolUse" ] && exec "$PY" "$AGENTS/hooks/guard.py"
  exit 0
fi

case "$EVENT" in
  PreToolUse)
    exec "$PY" "$AGENTS/hooks/guard.py"
    ;;

  SessionStart)
    cat >/dev/null 2>&1 || true   # payload non utilisé
    echo "=== CONTEXTE AUTOMATIQUE (HOOK SessionStart) ==="
    if [ -f "task_plan.md" ] || [ -f "progress.md" ] || [ -f "findings.md" ]; then
      echo "[Projet] Fichiers de suivi détectés dans $(pwd) :"
      [ -f "task_plan.md" ] && echo "--- task_plan.md ---" && head -n 30 task_plan.md
      [ -f "findings.md" ] && echo "--- findings.md ---" && head -n 20 findings.md
      [ -f "progress.md" ] && echo "--- progress.md ---" && tail -n 25 progress.md
    fi
    if [ -f "$VAULT_INDEX" ]; then
      echo "--- Mémoire Obsidian (00-Index/MEMORY.md) ---"
      head -n 45 "$VAULT_INDEX"
    fi
    PENDING=$(ls "$AGENTS/kb/state/queue/"*.json 2>/dev/null | wc -l | tr -d ' ')
    if [ "${PENDING:-0}" -gt 0 ]; then
      echo "--- Pipeline kb : $PENDING capture(s) en attente (LLM headless indisponible). Diagnostic : ~/.agents/bin/kb status ---"
    fi
    echo "(La capture vers Obsidian est automatique via hooks ; continue néanmoins à noter les décisions importantes.)"
    ;;

  Stop|PreCompact|SessionEnd)
    # Lit le payload (transcript_path, session_id, cwd) et lance le worker en arrière-plan.
    cd "$AGENTS" && "$PY" -m kb capture-hook "$EVENT" 2>>"$AGENTS/logs/hooks-errors.log" || true
    if [ "$EVENT" = "PreCompact" ]; then
      echo "=== COMPACTION : un récap de la session est envoyé automatiquement dans Obsidian (AgentMemory/05-Sessions). ==="
    fi
    exit 0
    ;;
esac
exit 0
