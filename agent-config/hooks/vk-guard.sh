#!/bin/sh
# Hook Claude Code PreToolUse → `vk guard` (bloque .env, clés privées, commandes destructives).
# Code 2 = bloqué (message sur stderr renvoyé à l'agent), 0 = autorisé.
resolve_vk() {
  if [ -n "${VK_BIN:-}" ] && command -v "$VK_BIN" >/dev/null 2>&1; then
    command -v "$VK_BIN"
    return 0
  fi
  if command -v vk >/dev/null 2>&1; then
    command -v vk
    return 0
  fi
  for cand in "$HOME/.local/bin/vk" "$HOME/.cargo/bin/vk" "$HOME/.agents/vault-keeper/target/release/vk"; do
    if [ -x "$cand" ]; then
      printf '%s\n' "$cand"
      return 0
    fi
  done
  return 1
}

if ! VK=$(resolve_vk); then
  if [ "${VK_GUARD_ALLOW_MISSING:-0}" = "1" ]; then
    echo "vk-guard : binaire vk introuvable (autorisé par VK_GUARD_ALLOW_MISSING=1)" >&2
    exit 0
  fi
  echo "vk-guard : binaire vk introuvable — action bloquée par sécurité (installez vk ou exportez VK_GUARD_ALLOW_MISSING=1)" >&2
  exit 2
fi
exec "$VK" guard
