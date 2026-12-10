# shellcheck shell=sh
# Journaux des hooks agent-brain : lignes horodatées bornées et compteurs locaux anonymes.
# Sourcé par common.sh (utilise AB_STATE et AB_HOOK).

# ab_log : ajoute une ligne horodatée à un journal borné. Usage : ab_log <fichier> <max> <ligne>.
ab_log() {
  mkdir -p "$(dirname "$1")" 2>/dev/null || return 0
  printf '%s %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "$3" >>"$1" 2>/dev/null || return 0
  _al_n=$(wc -l <"$1" 2>/dev/null | tr -d ' ')
  if [ "${_al_n:-0}" -gt "$2" ]; then
    tail -n "$2" "$1" >"$1.tmp.$$" 2>/dev/null && mv "$1.tmp.$$" "$1" 2>/dev/null
    rm -f "$1.tmp.$$" 2>/dev/null
  fi
  return 0
}

# ab_metric : compteur local anonyme (date, hook, résultat ; jamais de contenu, de chemin
# ni de commande) dans hooks-metrics.log, borné à 2000 lignes. AGENT_BRAIN_NO_METRICS=1 le coupe.
ab_metric() {
  [ "${AGENT_BRAIN_NO_METRICS:-0}" = 1 ] && return 0
  mkdir -p "$AB_STATE" 2>/dev/null || return 0
  _am_f="$AB_STATE/hooks-metrics.log"
  printf '%s hook=%s result=%s\n' "$(date -u +%Y-%m-%d)" "$AB_HOOK" "$1" >>"$_am_f" 2>/dev/null || return 0
  _am_n=$(wc -l <"$_am_f" 2>/dev/null | tr -d ' ')
  if [ "${_am_n:-0}" -gt 2000 ]; then
    tail -n 2000 "$_am_f" >"$_am_f.tmp.$$" 2>/dev/null && mv "$_am_f.tmp.$$" "$_am_f" 2>/dev/null
    rm -f "$_am_f.tmp.$$" 2>/dev/null
  fi
  return 0
}
