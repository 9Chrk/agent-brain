#!/bin/sh
# Hook Claude Code PreToolUse → `sy guard` (bloque .env, clés privées, commandes destructives).
# Code 2 = bloqué (message sur stderr renvoyé à l'agent), 0 = autorisé.
resolve_sy() {
  if [ -n "${SY_BIN:-}" ] && command -v "$SY_BIN" >/dev/null 2>&1; then
    command -v "$SY_BIN"
    return 0
  fi
  if command -v sy >/dev/null 2>&1; then
    command -v sy
    return 0
  fi
  for cand in "$HOME/.local/bin/sy" "$HOME/.cargo/bin/sy"; do
    if [ -x "$cand" ]; then
      printf '%s\n' "$cand"
      return 0
    fi
  done
  return 1
}

if ! SY=$(resolve_sy); then
  if [ "${SY_GUARD_ALLOW_MISSING:-0}" = "1" ]; then
    echo "sy-guard : binaire sy introuvable (autorisé par SY_GUARD_ALLOW_MISSING=1)" >&2
    exit 0
  fi
  echo "sy-guard : binaire sy introuvable — action bloquée par sécurité (installez sy ou exportez SY_GUARD_ALLOW_MISSING=1)" >&2
  exit 2
fi
exec "$SY" guard
