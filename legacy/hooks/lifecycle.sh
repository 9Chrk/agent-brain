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

# Le claude headless lancé par la capture (kb ou vk) ne doit jamais redéclencher la capture
if [ -n "${KB_CAPTURE_CHILD:-}${VK_CHILD:-}" ]; then
  [ "$EVENT" = "PreToolUse" ] && exec "$PY" "$AGENTS/hooks/guard.py"
  exit 0
fi

case "$EVENT" in
  PreToolUse)
    exec "$PY" "$AGENTS/hooks/guard.py"
    ;;

  SessionStart)
    cd "$AGENTS" && "$PY" -m kb.hook session-start
    ;;

  Stop|PreCompact|SessionEnd)
    # Enregistrement ultra-léger dans SQLite + Spool (< 15 ms, zéro appel LLM).
    cd "$AGENTS" && "$PY" -m kb.hook checkpoint "$EVENT" 2>>"$AGENTS/logs/hooks-errors.log" || true
    exit 0
    ;;
esac
exit 0
