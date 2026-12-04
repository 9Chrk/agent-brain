#!/bin/sh
# Hook Claude Code SessionStart → court contexte (fiche projet ou fichiers de suivi) sur stdout.
[ -n "${SY_CHILD:-}${KB_CAPTURE_CHILD:-}" ] && exit 0
SY="${SY_BIN:-sy}"
if ! command -v "$SY" >/dev/null 2>&1; then
  for cand in "$HOME/.local/bin/sy" "$HOME/.cargo/bin/sy"; do
    [ -x "$cand" ] && SY="$cand" && break
  done
fi
command -v "$SY" >/dev/null 2>&1 || [ -x "$SY" ] || exit 0
"$SY" context --hook 2>/dev/null || true
exit 0
