#!/bin/sh
# Hook Claude Code SessionStart → court contexte (fiche projet ou fichiers de suivi) sur stdout.
VK="${VK_BIN:-vk}"
command -v "$VK" >/dev/null 2>&1 || exit 0
"$VK" context --hook 2>/dev/null || true
exit 0
