#!/bin/sh
# Hook SubagentStart (--start) / SubagentStop — journal local, jamais bloquant.
# Écrit une ligne par sous-agent terminé : client, type, modèle, durée, statut.
# Aucun contenu de conversation n'est lu ni enregistré. Journal borné (SUBAGENT_LOG_MAX_LINES).
. "$(dirname "$0")/lib/common.sh"
ab_init subagent-log "$@"
ab_skipped && exit 0

LOG="$AB_STATE/subagents.log"
STARTS="$AB_STATE/subagent-starts"
AGENT_ID=$(ab_json .agent_id)
KEY=$(ab_key "$(ab_json .session_id)|${AGENT_ID:-none}")
NOW=$(date +%s)

if [ "$AB_MODE" = --start ]; then
  mkdir -p "$STARTS" 2>/dev/null && printf '%s %s\n' "$NOW" "$(ab_json .model | tr -d ' ')" >"$STARTS/$KEY"
  # Ménage : départs orphelins de plus d'un jour.
  find "$STARTS" -type f -mtime +1 -exec rm -f {} + 2>/dev/null
  exit 0
fi

DURATION="?"
MODEL=$(ab_json .model | tr -d ' ')
if [ -f "$STARTS/$KEY" ]; then
  read -r START START_MODEL <"$STARTS/$KEY"
  DURATION="$((NOW - START))s"
  [ -n "$MODEL" ] || MODEL=$START_MODEL
  rm -f "$STARTS/$KEY"
fi
STATUS=completed
[ "$(ab_json .stop_hook_active)" = true ] && STATUS=continued
[ -z "$(ab_json .last_assistant_message | head -c 1)" ] && STATUS="$STATUS,empty"
TYPE=$(ab_json .agent_type | tr -d ' ')
ab_log "$LOG" "$(ab_conf SUBAGENT_LOG_MAX_LINES 500)" \
  "client=$AB_CLIENT project=$(basename "$AB_PROJECT") type=${TYPE:-default} model=${MODEL:-?} duration=$DURATION status=$STATUS"
exit 0
