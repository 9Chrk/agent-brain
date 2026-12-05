# shellcheck shell=sh disable=SC2034
# Cas de test de la fusion des hooks (install-sy-hooks.sh), sans toucher au vrai HOME.
NEEDS_JSON=1
if command -v jq >/dev/null 2>&1 && [ "$ENGINE" = jq ]; then
  S="$HOME/.claude/settings.json"
  cat >"$S" <<JSON
{"model":"opus","hooks":{
  "PreToolUse":[{"matcher":"*","hooks":[{"type":"command","command":"sh $AGENTS_HOME/hooks/vk-guard.sh"}]},
                {"matcher":"Bash","hooks":[{"type":"command","command":"my-own-hook.sh"}]}],
  "Stop":[{"hooks":[{"type":"command","command":"sh $AGENTS_HOME/hooks/sy-capture.sh Stop"}]}]}}
JSON
  I="sh $HOOKS_DIR/install-sy-hooks.sh"
  $I --client claude >/dev/null 2>&1
  assert "install : --dry-run ne modifie rien" grep -q 'vk-guard' "$S"
  $I --apply --client claude >/dev/null 2>&1
  assert "install : ancienne entrée retirée" sh -c "! grep -q vk-guard '$S'"
  assert "install : hook personnel conservé" grep -q 'my-own-hook.sh' "$S"
  assert "install : réglages conservés" test "$(jq -r .model "$S")" = opus
  assert "install : git-guard branché" grep -q "/.agents/hooks/git-guard.sh" "$S"
  assert "install : sauvegarde créée" sh -c "ls '$S'.bak.* >/dev/null 2>&1"
  before=$(jq -S . "$S")
  out=$($I --apply --client claude 2>/dev/null)
  assert "install : idempotent" test "$(jq -S . "$S")" = "$before"
  assert "install : « déjà à jour »" sh -c "printf '%s' \"\$1\" | grep -q 'déjà à jour'" _ "$out"
  $I --apply --client codex >/dev/null 2>&1
  assert "install : hooks.json Codex créé" test "$(jq '.hooks.PreToolUse | length' "$HOME/.codex/hooks.json")" -ge 2
  assert "install : Codex reçoit --client codex" grep -q 'git-guard.sh --client codex' "$HOME/.codex/hooks.json"
  printf '{broken' >"$S"
  assert "install : JSON invalide refusé" sh -c "! $I --apply --client claude >/dev/null 2>&1"
fi
NEEDS_JSON=0
