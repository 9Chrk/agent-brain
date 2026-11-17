#!/usr/bin/env bash
set -euo pipefail

EVENT="${1:-SessionStart}"
VAULT_INDEX="$HOME/Obsidian/AgentMemory/00-Index/MEMORY.md"

case "$EVENT" in
  PreToolUse)
    PAYLOAD=""
    if [ ! -t 0 ]; then
      PAYLOAD=$(cat || true)
    fi
    if [ -n "$PAYLOAD" ]; then
      python3 - "$PAYLOAD" << 'INNER_PY'
import json, re, sys

raw = sys.argv[1]
try:
    data = json.loads(raw)
except Exception:
    sys.exit(0)

tool_name = str(data.get("tool_name", ""))
tool_input = json.dumps(data.get("tool_input", {}), ensure_ascii=False)

secret_patterns = [
    r'(^|[/\"'\s])\.env(\.[a-zA-Z0-9_-]+)?($|[/\"'\s])',
    r'(id_rsa|id_ed25519|\.pem|\.p12|\.key|credentials\.json|secrets\.json)',
]

destructive_patterns = [
    r'rm\s+(-[a-zA-Z]*r[a-zA-Z]*f|-[a-zA-Z]*f[a-zA-Z]*r)\s+(/|~|\$HOME|\.\.)',
    r'git\s+push\s+.*(--force|-f)',
    r'git\s+reset\s+--hard',
    r'DROP\s+(TABLE|DATABASE)',
]

for pat in secret_patterns:
    if re.search(pat, tool_input, re.IGNORECASE):
        sys.stderr.write(f"[BLOQUÉ par PreToolUse] Accès interdit à un fichier sensible ({tool_name}).
")
        sys.exit(2)

for pat in destructive_patterns:
    if re.search(pat, tool_input, re.IGNORECASE):
        sys.stderr.write(f"[BLOQUÉ par PreToolUse] Commande destructive bloquée ({tool_name}).
")
        sys.exit(2)

sys.exit(0)
INNER_PY
    fi
    ;;

  SessionStart)
    echo "=== CONTEXTE AUTOMATIQUE (HOOK SessionStart) ==="
    if [ -f "task_plan.md" ] || [ -f "progress.md" ]; then
      echo "[Projet] Fichiers de suivi detectes dans $(pwd) :"
      [ -f "task_plan.md" ] && echo "--- task_plan.md ---" && head -n 30 task_plan.md
      [ -f "progress.md" ] && echo "--- progress.md ---" && tail -n 25 progress.md
    fi
    if [ -f "$VAULT_INDEX" ]; then
      echo "--- Memoire Obsidian (00-Index/MEMORY.md) ---"
      head -n 40 "$VAULT_INDEX"
    fi
    ;;

  PreCompact)
    echo "=== ALERTE COMPACTION (HOOK PreCompact) ==="
    echo "Le contexte va etre compresse. Sauvegarde l'etat dans progress.md / findings.md et dans Obsidian si une decision majeure a ete prise."
    ;;

  Stop)
    nohup python3 "$HOME/.agents/hooks/auto_obsidian.py" session "$(pwd)" >/dev/null 2>&1 &
    if git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
      DIRTY=$(git status --porcelain 2>/dev/null | head -n 10 || true)
      if [ -n "$DIRTY" ]; then
        echo "=== VERIFICATION FIN DE TACHE (HOOK Stop)
    nohup python3 "$HOME/.agents/hooks/auto_obsidian.py" session "$(pwd)" >/dev/null 2>&1 & ==="
        echo "$DIRTY"
        echo "Rappel : verifie les tests cibles et mets a jour progress.md / Obsidian si necessaire."
      fi
    fi
    ;;
esac
