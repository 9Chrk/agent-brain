#!/bin/sh
# Hook PreToolUse (Write/Edit/MultiEdit/NotebookEdit/Bash/apply_patch) — BLOQUANT, non
# désactivable. L'agent ne peut ni s'accorder l'échappatoire (.agent-brain/skip,
# ~/.agents/hooks/skip), ni réécrire les hooks (~/.agents/hooks/), ni toucher à la section
# hooks de ~/.claude/settings*.json / ~/.codex/hooks.json / config.toml. Seul un humain le peut.
. "$(dirname "$0")/lib/common.sh"
ab_init self-protect "$@"
# Volontairement aucun ab_guard_start : ce garde ne se saute pas.

HOOKS_HOME=$(cd "$AGENTS_HOME/hooks" 2>/dev/null && pwd -P || printf '%s' "$AGENTS_HOME/hooks")
DENY="modification refusée : l'échappatoire et les règles des hooks ne se modifient que par un humain. Si un hook te bloque à tort, explique-le à l'utilisateur et laisse-le décider."

# protected_path : vrai si le chemin (absolu) est protégé. Écrit « exempt » sur stdout
# pour le marqueur d'exemption (autorisé mais signalé à l'humain).
protected_path() {
  if ! _pp_dir=$(cd "$(dirname "$1")" 2>/dev/null && pwd -P); then _pp_dir=$(dirname "$1"); fi
  _pp="$_pp_dir/${1##*/}"
  case "$_pp" in
    */.agent-brain/exempt) echo exempt; return 1 ;;
    */.agent-brain | */.agent-brain/*) return 0 ;;
    "$HOOKS_HOME" | "$HOOKS_HOME"/* | "$AGENTS_HOME/hooks" | "$AGENTS_HOME/hooks/"*) return 0 ;;
    */.codex/hooks.json) return 0 ;;
  esac
  return 1
}

# hook_config_path : vrai si le chemin est un fichier de réglages contenant des hooks.
hook_config_path() {
  case "$1" in */.claude/settings.json | */.claude/settings.local.json | */.codex/config.toml) return 0 ;; esac
  return 1
}

# touches_hooks_section : vrai si l'édition d'un fichier de réglages concerne les hooks.
touches_hooks_section() {
  _th_new=$(ab_written_text)
  _th_old=$({
    ab_json .tool_input.old_string
    ab_json '.tool_input.edits[].old_string'
  })
  if [ "$(ab_json .tool_name)" = Write ] && [ -f "$1" ] && command -v jq >/dev/null 2>&1; then
    # Réécriture complète : on compare la section hooks avant / après.
    _th_a=$(jq -cS '[.hooks, .disableAllHooks]' "$1" 2>/dev/null)
    _th_b=$(printf '%s' "$_th_new" | jq -cS '[.hooks, .disableAllHooks]' 2>/dev/null)
    [ "$_th_a" != "$_th_b" ]
    return
  fi
  printf '%s\n%s' "$_th_new" "$_th_old" | grep -Eiq 'hook|PreToolUse|PostToolUse|SessionStart|UserPromptSubmit|"Stop"|\[\[?Stop'
}

# check_files : contrôle des fichiers écrits par Write/Edit/apply_patch.
check_files() {
  ab_tool_files | while IFS= read -r _cf; do
    [ -n "$_cf" ] || continue
    _cf_kind=$(protected_path "$_cf") && { echo "block $_cf"; continue; }
    [ "$_cf_kind" = exempt ] && echo "exempt $_cf"
    if hook_config_path "$_cf" && touches_hooks_section "$_cf"; then echo "block $_cf"; fi
  done
}

# run_pattern : motif ERE qui reconnaît le script $1 en position d'exécution — en tête de
# commande ou après ; & | ( $( `, éventuellement précédé de sudo / env / sh / bash / source
# et d'un chemin, ou en tête d'une chaîne passée à sh -c. Un simple argument (wc, grep, cat,
# git log…) ne correspond pas.
run_pattern() {
  _rp_path='([^[:space:];&|()`]*/)?'
  _rp_shell='(sh|bash|zsh|dash|ksh|source|\.)[[:space:]]+(-[A-Za-z]+[[:space:]]+)*'
  _rp_start='(^|[;&|(`]|\$\()[[:space:]]*((sudo|exec|env|command|nohup|time)[[:space:]]+)*'
  printf '(%s(%s)?%s|["'"'"'][[:space:]]*%s%s)%s' "$_rp_start" "$_rp_shell" "$_rp_path" "$_rp_shell" "$_rp_path" "$1"
}

# check_command : contrôle heuristique d'une commande shell visant un chemin protégé.
check_command() {
  _cc=$(ab_command)
  [ -n "$_cc" ] || return 0
  # Neutralise les redirections inoffensives avant de chercher une écriture.
  _cc_w=$(printf '%s' "$_cc" | sed -E -e 's#[0-9]*>&[0-9-]##g' -e 's#[0-9&]*>>?[[:space:]]*/dev/null##g')
  _cc_b='(^|[^A-Za-z0-9_-])'
  _cc_e='([^A-Za-z0-9_-]|$)'
  _cc_mut=">|${_cc_b}(tee|mv|cp|rm|ln|chmod|chown|touch|truncate|install|dd|rsync|unlink|rmdir|python3?|node|ruby|perl)${_cc_e}"
  _cc_mut="$_cc_mut|${_cc_b}sed[^|;&]*[[:space:]]-[a-zA-Z]*i|${_cc_b}git[^|;&]*[[:space:]](checkout|restore|reset|rm|mv|apply|am|stash|clean|switch|rebase|merge|cherry-pick)${_cc_e}"
  # « /+ » : une barre doublée (.agent-brain//skip) vise le même fichier.
  _cc_hooks="$(printf '%s' "$AGENTS_HOME/hooks" | sed 's/[.[\*^$]/\\&/g')|\.agents/+hooks|AGENTS_HOME[}]?/+hooks|\.agent-brain/+(skip|hooks\.conf)|\.codex/+hooks\.json"
  # Depuis le clone ~/.agents, un chemin relatif « hooks/… » vise aussi les hooks en place.
  case "$AB_CWD/" in "$AGENTS_HOME"/*) _cc_hooks="$_cc_hooks|(^|[[:space:]=/'\"])hooks/" ;; esac
  printf '%s' "$_cc_w" | grep -Eq "cd[[:space:]]+[^;&|]*\.agents/?([[:space:]]|;|&|$)" && _cc_hooks="$_cc_hooks|(^|[[:space:]=/'\"])hooks/"
  printf '%s' "$_cc_w" | grep -Eq "${_cc_b}(rm|mv)[[:space:]][^;&|]*\.agent-brain" && echo "block commande"
  if printf '%s' "$_cc_w" | grep -Eq "$_cc_hooks" && printf '%s' "$_cc_w" | grep -Eq "$_cc_mut"; then
    echo "block commande"
  fi
  if printf '%s' "$_cc_w" | grep -Eq '\.claude/settings(\.local)?\.json|\.codex/config\.toml|disableAllHooks' &&
    printf '%s' "$_cc_w" | grep -Eq "$_cc_mut"; then
    echo "block commande"
  fi
  # Fusion des hooks dans les réglages : action humaine (install.sh l'applique par défaut).
  printf '%s' "$_cc" | grep -Eq 'install-sy-hooks\.sh[^;&|]*--apply' && echo "block commande"
  # Seule l'exécution compte : lire, chercher ou compter install.sh / brain reste permis.
  printf '%s' "$_cc" | grep -Eq "$(run_pattern 'install\.sh([[:space:];&|)`"'"'"']|$)')" &&
    ! printf '%s' "$_cc" | grep -Eq 'install\.sh[^;&|]*(--dry-run|--no-hooks)' && echo "block commande"
  # Même chose pour le CLI brain : setup / apply / uninstall / update / upgrade réécrivent les hooks des
  # agents. update ne tourne que lancé par le hook de démarrage, jamais par l'agent.
  # brain profile use bascule le profil puis réapplique : même traitement qu'apply.
  printf '%s' "$_cc" | grep -Eq "$(run_pattern 'brain[[:space:]]+(setup|apply|uninstall|update|upgrade|profile[[:space:]]+use)')" &&
    ! printf '%s' "$_cc" | grep -Eq 'brain[[:space:]][^;&|]*(--dry-run|--no-hooks)' && echo "block commande"
  # L'agent ne peut pas non plus contourner self-protect via brain project exempt|skip (même --dry-run) ;
  # brain project check reste permis en lecture seule.
  printf '%s' "$_cc" | grep -Eq "$(run_pattern 'brain([[:space:]]+((-C|--dir|--profile)[[:space:]]+[^[:space:];&|]+|-[^[:space:];&|]+))*[[:space:]]+project([[:space:]]+((-C|--dir|--profile)[[:space:]]+[^[:space:];&|]+|-[^[:space:];&|]+))*[[:space:]]+(exempt|skip)([[:space:];&|)`"'"'"']|$)')" &&
    echo "block commande"
  # Le marqueur n'est signalé que s'il est écrit : le citer (grep, cat, texte d'un doc) ne compte pas.
  printf '%s' "$_cc_w" | grep -Eq '\.agent-brain/exempt' && printf '%s' "$_cc_w" | grep -Eq "$_cc_mut" &&
    echo "exempt commande"
  return 0
}

RESULT=$({
  check_files
  check_command
})
case "$RESULT" in
  *block*) ab_block "$DENY" ;;
esac
case "$RESULT" in
  *exempt*)
    ab_log "$AB_STATE/skip.log" 500 "hook=self-protect event=exempt-marker client=$AB_CLIENT project=$AB_PROJECT"
    ab_context "Marqueur .agent-brain/exempt : ne le pose qu'avec l'accord explicite de l'utilisateur (projet hors cadre)." \
      "agent-brain : l'agent marque ce projet comme exempté (.agent-brain/exempt)."
    ;;
esac
exit 0
