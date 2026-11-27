#!/bin/sh
# Hook Claude Code PreToolUse → `vk guard` (bloque .env, clés privées, commandes destructives).
# Code 2 = bloqué (message sur stderr renvoyé à l'agent), 0 = autorisé.
VK="${VK_BIN:-vk}"
if ! command -v "$VK" >/dev/null 2>&1; then
  echo "vk-guard : binaire vk introuvable, garde-fou inactif" >&2
  exit 0
fi
exec "$VK" guard
