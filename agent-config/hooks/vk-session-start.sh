#!/bin/sh
# Hook Claude Code SessionStart → court contexte (fiche projet ou fichiers de suivi) sur stdout.
[ -n "${VK_CHILD:-}${KB_CAPTURE_CHILD:-}" ] && exit 0
VK="${VK_BIN:-vk}"
if ! command -v "$VK" >/dev/null 2>&1; then
  for cand in "$HOME/.local/bin/vk" "$HOME/.cargo/bin/vk" "$HOME/.agents/vault-keeper/target/release/vk"; do
    [ -x "$cand" ] && VK="$cand" && break
  done
fi
command -v "$VK" >/dev/null 2>&1 || [ -x "$VK" ] || exit 0
"$VK" context --hook 2>/dev/null || true
exit 0
