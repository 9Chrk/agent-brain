#!/bin/sh
# Hook Claude Code / Codex (Stop / PreCompact / SessionEnd) → Vault Keeper.
# Met la session en file en quelques millisecondes (aucun appel LLM ici) ;
# l'app Vault Keeper ou `vk daemon` traite la file. Ne bloque jamais la session (exit 0).
#   usage (Claude) : sh ~/.agents/agent-config/hooks/vk-capture.sh Stop
#   usage (Codex)  : sh ~/.agents/agent-config/hooks/vk-capture.sh --client codex Stop
[ -n "${VK_CHILD:-}${KB_CAPTURE_CHILD:-}" ] && exit 0 # agent enfant : pas de boucle

CLIENT="${VK_HOOK_CLIENT:-claude}"
EVENT=""
while [ $# -gt 0 ]; do
  case "$1" in
    --client)
      if [ $# -ge 2 ]; then
        CLIENT="$2"
        shift 2
      else
        shift
      fi
      ;;
    --client=*)
      CLIENT="${1#--client=}"
      shift
      ;;
    *)
      if [ -z "$EVENT" ]; then
        EVENT="$1"
      fi
      shift
      ;;
  esac
done
[ -n "$EVENT" ] || EVENT="Stop"

STATE_DIR="${VK_HOME:-${XDG_STATE_HOME:-$HOME/.local/state}/vault-keeper}"
LOG_FILE="${VK_HOOK_LOG:-$STATE_DIR/hook-diagnostics.log}"
MAX_LINES="${VK_HOOK_LOG_MAX_LINES:-200}"

# Journal local borné, strictement sans contenu de conversation ni stdin.
append_diag() {
  _status="$1"
  _extra="${2:-}"
  [ "$LOG_FILE" = "/dev/null" ] && return 0
  _dir=$(dirname "$LOG_FILE")
  mkdir -p "$_dir" 2>/dev/null || return 0
  _ts=$(date -u +"%Y-%m-%dT%H:%M:%SZ" 2>/dev/null || echo "unknown")
  if [ -n "$_extra" ]; then
    printf '%s client=%s event=%s status=%s %s\n' "$_ts" "$CLIENT" "$EVENT" "$_status" "$_extra" >>"$LOG_FILE" 2>/dev/null || return 0
  else
    printf '%s client=%s event=%s status=%s\n' "$_ts" "$CLIENT" "$EVENT" "$_status" >>"$LOG_FILE" 2>/dev/null || return 0
  fi
  if [ -f "$LOG_FILE" ]; then
    _lines=$(wc -l <"$LOG_FILE" 2>/dev/null | tr -d ' ')
    case "$_lines" in
      ''|*[!0-9]*) _lines=0 ;;
    esac
    if [ "$_lines" -gt "$MAX_LINES" ]; then
      _tmp="${LOG_FILE}.tmp.$$"
      if tail -n "$MAX_LINES" "$LOG_FILE" >"$_tmp" 2>/dev/null; then
        mv "$_tmp" "$LOG_FILE" 2>/dev/null || rm -f "$_tmp" 2>/dev/null || true
      else
        rm -f "$_tmp" 2>/dev/null || true
      fi
    fi
  fi
  return 0
}

VK=""
if [ -n "${VK_BIN:-}" ]; then
  if [ -x "$VK_BIN" ] && [ ! -d "$VK_BIN" ]; then
    VK="$VK_BIN"
  elif command -v "$VK_BIN" >/dev/null 2>&1; then
    VK=$(command -v "$VK_BIN")
  fi
else
  if command -v vk >/dev/null 2>&1; then
    VK=$(command -v vk)
  else
    for cand in "$HOME/.local/bin/vk" "$HOME/.cargo/bin/vk" "$HOME/.agents/vault-keeper/target/release/vk"; do
      if [ -x "$cand" ] && [ ! -d "$cand" ]; then
        VK="$cand"
        break
      fi
    done
  fi
fi

if [ -z "$VK" ]; then
  append_diag "binary_missing"
  exit 0
fi

ERR_TMP=""
if [ "$LOG_FILE" != "/dev/null" ]; then
  _dir=$(dirname "$LOG_FILE")
  if mkdir -p "$_dir" 2>/dev/null && touch "${_dir}/.vk-hook-err.$$" 2>/dev/null; then
    ERR_TMP="${_dir}/.vk-hook-err.$$"
  fi
fi

if [ -n "$ERR_TMP" ]; then
  VK_HOOK_CLIENT="$CLIENT" "$VK" capture --hook --event "$EVENT" 2>"$ERR_TMP"
  RC=$?
  if [ "$RC" -ne 0 ]; then
    append_diag "exec_error" "exit=$RC"
  elif [ -s "$ERR_TMP" ]; then
    _msg=$(head -n 1 "$ERR_TMP" 2>/dev/null | tr '\r\n\t' '   ' | cut -c1-160)
    append_diag "capture_stderr" "detail=$_msg"
  fi
  rm -f "$ERR_TMP" 2>/dev/null || true
else
  VK_HOOK_CLIENT="$CLIENT" "$VK" capture --hook --event "$EVENT" 2>/dev/null || true
fi

# Sans app ni daemon : VK_CAPTURE_RUN=1 traite la file en arrière-plan.
if [ "${VK_CAPTURE_RUN:-0}" = "1" ]; then
  nohup "$VK" run --max 5 >/dev/null 2>&1 &
fi
exit 0
