# shellcheck shell=sh disable=SC2034
# Cas de test d'ab_find_sy, sy-capture et sy-guard (sourcé par run.sh).

# 1. ab_find_sy : SY_BIN manquant ne retombe jamais sur PATH ni $HOME.
mkdir -p "$HOME/.local/bin" "$HOME/.cargo/bin" "$HOME/Applications/Synapse.app/Contents/MacOS"
printf '#!/bin/sh\necho local-sy\n' >"$HOME/.local/bin/sy"
printf '#!/bin/sh\necho app-sy\n' >"$HOME/Applications/Synapse.app/Contents/MacOS/sy"
chmod +x "$HOME/.local/bin/sy" "$HOME/Applications/Synapse.app/Contents/MacOS/sy"

assert "ab_find_sy échoue si SY_BIN pointe un absent" sh -c '
  AB_LIB="$1/lib"; . "$1/lib/common.sh"
  ! ab_find_sy >/dev/null 2>&1
' _ "$HOOKS_DIR"

assert "ab_find_sy trouve ~/.local/bin/sy avant .app" sh -c '
  unset SY_BIN
  AB_LIB="$1/lib"; . "$1/lib/common.sh"
  _r=$(ab_find_sy)
  [ "$_r" = "$HOME/.local/bin/sy" ]
' _ "$HOOKS_DIR"

rm -f "$HOME/.local/bin/sy"
assert "ab_find_sy trouve ~/Applications/Synapse.app" sh -c '
  unset SY_BIN
  AB_LIB="$1/lib"; . "$1/lib/common.sh"
  _r=$(ab_find_sy)
  [ "$_r" = "$HOME/Applications/Synapse.app/Contents/MacOS/sy" ]
' _ "$HOOKS_DIR"
rm -f "$HOME/Applications/Synapse.app/Contents/MacOS/sy"

# 2. sy-guard : absent => blocage (2), ou autorisé avec SY_GUARD_ALLOW_MISSING=1, ou relaie stdin.
assert "sy-guard sans sy sort en code 2" sh -c '
  printf "{}" | sh "$1/sy-guard.sh" 2>/dev/null
  [ "$?" -eq 2 ]
' _ "$HOOKS_DIR"

assert "sy-guard avec SY_GUARD_ALLOW_MISSING=1 sort 0" sh -c '
  printf "{}" | SY_GUARD_ALLOW_MISSING=1 sh "$1/sy-guard.sh" 2>/dev/null
' _ "$HOOKS_DIR"

cat <<EOF >"$HOME/Applications/Synapse.app/Contents/MacOS/sy"
#!/bin/sh
cat >"$SANDBOX/guard-stdin"
exit 0
EOF
chmod +x "$HOME/Applications/Synapse.app/Contents/MacOS/sy"
assert "sy-guard trouvé via .app reçoit stdin intact" sh -c '
  unset SY_BIN
  printf "{\"guard\":true}" | sh "$1/sy-guard.sh"
  grep -q "{\"guard\":true}" "$2/guard-stdin"
' _ "$HOOKS_DIR" "$SANDBOX"
rm -f "$HOME/Applications/Synapse.app/Contents/MacOS/sy"

# 3. sy-capture : diagnostic binary_missing, transmission stdin/client, et timeout <= 2s.
_cap_log="$SANDBOX/sy-capture-diag.log"
SY_HOOK_LOG="$_cap_log" t "sy-capture sans sy reste non bloquant" sy-capture bash.json 0 - --client claude Stop
assert "sy-capture journalise binary_missing" grep -q "binary_missing" "$_cap_log"

cat <<EOF >"$SANDBOX/fake-sy"
#!/bin/sh
_in=\$(cat)
printf '%s|%s\n' "\${SY_HOOK_CLIENT:-}" "\$_in" >"$SANDBOX/cap-out"
EOF
chmod +x "$SANDBOX/fake-sy"
SY_BIN="$SANDBOX/fake-sy" SY_HOOK_LOG="$_cap_log" t "sy-capture transmet client et stdin" sy-capture bash.json 0 - --client codex Stop
assert "sy-capture transmet --client codex et le JSON stdin" grep -q '^codex|{.*"Bash"' "$SANDBOX/cap-out"

if command -v timeout >/dev/null 2>&1 || command -v gtimeout >/dev/null 2>&1; then
  cat <<'EOF' >"$SANDBOX/slow-sy"
#!/bin/sh
sleep 3
EOF
  chmod +x "$SANDBOX/slow-sy"
  SY_BIN="$SANDBOX/slow-sy" SY_CAPTURE_TIMEOUT=1 SY_HOOK_LOG="$_cap_log" \
    t "sy-capture expire proprement sans bloquer" sy-capture bash.json 0 - Stop
  assert "sy-capture journalise capture_timeout" grep -q "capture_timeout" "$_cap_log"
fi
