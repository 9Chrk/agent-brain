#!/bin/sh
# Hook Notification (Claude Code) / PermissionRequest (Codex) — confort, jamais bloquant.
# Prévient l'humain quand l'agent attend une réponse ou une autorisation : notification
# système (macOS, Linux, Windows/WSL) et, si AGENT_BRAIN_NTFY_TOPIC est défini, push
# téléphone via ntfy. Le téléphone ne reçoit qu'un texte générique (jamais le contenu).
. "$(dirname "$0")/lib/common.sh"
ab_init notify "$@"
ab_skipped && exit 0
[ -n "${SY_CHILD:-}" ] && exit 0

# reason_text : phrase générique selon le type d'attente, vide si rien à signaler.
reason_text() {
  case "$AB_EVENT:$(ab_json .notification_type)" in
    PermissionRequest:* | *:permission_prompt) echo "attend ton autorisation" ;;
    *:idle_prompt | *:agent_needs_input | *:elicitation_dialog | *:elicitation_url_dialog) echo "attend ta réponse" ;;
    Notification:) echo "a besoin de toi" ;;
  esac
}

# clean : retire guillemets, antislashs et retours à la ligne (texte sûr pour les shells).
clean() {
  printf '%s' "$1" | tr '\n\r\t"`\\$' '       ' | cut -c1-"${2:-150}"
}

# notify_local : notification système de la machine.
notify_local() {
  case "$(uname -s 2>/dev/null)" in
    Darwin)
      if command -v terminal-notifier >/dev/null 2>&1; then
        terminal-notifier -title "$1" -message "$2" -group agent-brain
      else
        osascript -e "display notification \"$2\" with title \"$1\""
      fi ;;
    MINGW* | MSYS* | CYGWIN*) notify_windows "$1" "$2" ;;
    *)
      if grep -qi microsoft /proc/version 2>/dev/null && command -v powershell.exe >/dev/null 2>&1; then
        notify_windows "$1" "$2"
      elif command -v notify-send >/dev/null 2>&1; then
        notify-send -a agent-brain "$1" "$2"
      fi ;;
  esac
}

# notify_windows : bulle de notification Windows via PowerShell (Git Bash ou WSL).
notify_windows() {
  _nw_t=$(printf '%s' "$1" | sed "s/'/''/g")
  _nw_b=$(printf '%s' "$2" | sed "s/'/''/g")
  powershell.exe -NoProfile -Command "Add-Type -AssemblyName System.Windows.Forms; \$n = New-Object System.Windows.Forms.NotifyIcon; \$n.Icon = [System.Drawing.SystemIcons]::Information; \$n.Visible = \$true; \$n.ShowBalloonTip(5000, '$_nw_t', '$_nw_b', 'Info'); Start-Sleep -Seconds 6; \$n.Dispose()"
}

# notify_phone : push ntfy (serveur configurable), uniquement si un sujet est défini.
notify_phone() {
  [ -n "${AGENT_BRAIN_NTFY_TOPIC:-}" ] || return 0
  command -v curl >/dev/null 2>&1 || return 0
  _np_srv=${AGENT_BRAIN_NTFY_SERVER:-$(ab_conf NTFY_SERVER https://ntfy.sh)}
  if [ -n "${AGENT_BRAIN_NTFY_TOKEN:-}" ]; then
    curl -fsS -m 5 -H "Title: $1" -H "Tags: robot" -H "Authorization: Bearer $AGENT_BRAIN_NTFY_TOKEN" -d "$2" "$_np_srv/$AGENT_BRAIN_NTFY_TOPIC"
  else
    curl -fsS -m 5 -H "Title: $1" -H "Tags: robot" -d "$2" "$_np_srv/$AGENT_BRAIN_NTFY_TOPIC"
  fi
}

REASON=$(reason_text)
[ -n "$REASON" ] || exit 0
AGENT=$([ "$AB_CLIENT" = codex ] && echo Codex || echo "Claude Code")
TITLE="$AGENT — $(clean "$(basename "$AB_PROJECT")" 60)"
LOCAL_BODY="$AGENT $REASON. $(clean "$(ab_json .message)")"
PHONE_BODY="$AGENT $REASON."
if [ "${AGENT_BRAIN_NOTIFY_DRY:-0}" = 1 ]; then
  printf 'notify title=%s | local=%s | phone=%s\n' "$TITLE" "$LOCAL_BODY" "$([ -n "${AGENT_BRAIN_NTFY_TOPIC:-}" ] && echo "$PHONE_BODY" || echo off)"
  exit 0
fi
(notify_local "$TITLE" "$LOCAL_BODY" >/dev/null 2>&1 &)
(notify_phone "$TITLE" "$PHONE_BODY" >/dev/null 2>&1 &)
exit 0
