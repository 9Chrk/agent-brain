#!/bin/sh
# Hook Claude Code PostToolUse (Write|Edit) : formate le fichier touché (ruff / prettier).
# Sans rapport avec les coffres ; remplace post_tool_format.py (plus de Python requis).
payload=$(cat)
f=$(printf '%s' "$payload" | sed -n 's/.*"file_path"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1)
[ -n "$f" ] || f=$(printf '%s' "$payload" | sed -n 's/.*"path"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1)
[ -n "$f" ] && [ -f "$f" ] || exit 0
case "$f" in
  *.py)
    if command -v ruff >/dev/null 2>&1; then
      ruff check --fix --quiet "$f" >/dev/null 2>&1
      ruff format --quiet "$f" >/dev/null 2>&1
    fi ;;
  *.js|*.jsx|*.ts|*.tsx|*.json|*.css)
    p=./node_modules/.bin/prettier
    [ -x "$p" ] || p=$(command -v prettier 2>/dev/null)
    [ -n "$p" ] && "$p" --write --log-level silent "$f" >/dev/null 2>&1 ;;
esac
exit 0
