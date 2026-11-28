#!/bin/sh
# Hook Claude Code Stop / PreCompact / SessionEnd → Vault Keeper.
# Met la session en file en quelques millisecondes (aucun appel LLM ici) ;
# l'app Vault Keeper ou `vk daemon` traite la file. Ne bloque jamais la session.
#   usage (settings.json) : sh ~/.agents/agent-config/hooks/vk-capture.sh Stop
[ -n "${VK_CHILD:-}${KB_CAPTURE_CHILD:-}" ] && exit 0 # agent enfant : pas de boucle
VK="${VK_BIN:-vk}"
if ! command -v "$VK" >/dev/null 2>&1; then
  for cand in "$HOME/.local/bin/vk" "$HOME/.cargo/bin/vk" "$HOME/.agents/vault-keeper/target/release/vk"; do
    [ -x "$cand" ] && VK="$cand" && break
  done
fi
command -v "$VK" >/dev/null 2>&1 || [ -x "$VK" ] || exit 0
"$VK" capture --hook --event "${1:-Stop}" 2>>"${VK_HOOK_LOG:-/dev/null}" || true
# Sans app ni daemon : VK_CAPTURE_RUN=1 traite la file en arrière-plan.
if [ "${VK_CAPTURE_RUN:-0}" = "1" ]; then
  nohup "$VK" run --max 5 >/dev/null 2>&1 &
fi
exit 0
