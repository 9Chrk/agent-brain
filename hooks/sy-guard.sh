#!/bin/sh
# Hook Claude Code PreToolUse → `sy guard` (bloque .env, clés privées, commandes destructives).
# Code 2 = bloqué (message sur stderr renvoyé à l'agent), 0 = autorisé.
# Source les utilitaires communs sans appeler ab_init (stdin doit rester intact pour `sy guard`).
. "$(dirname "$0")/lib/common.sh"

if ! SY=$(ab_find_sy); then
  if [ "${SY_GUARD_ALLOW_MISSING:-0}" = "1" ]; then
    echo "sy-guard : binaire sy introuvable (autorisé par SY_GUARD_ALLOW_MISSING=1)" >&2
    exit 0
  fi
  echo "sy-guard : binaire sy introuvable — action bloquée par sécurité (installez sy ou exportez SY_GUARD_ALLOW_MISSING=1)" >&2
  exit 2
fi
exec "$SY" guard
