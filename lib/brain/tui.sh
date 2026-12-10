# shellcheck shell=sh disable=SC2034,SC2119,SC2120
# Interface plein écran du questionnaire (écrans, flèches, cases à cocher).
# Module de brain : sourcé par le script brain, pas exécuté seul. Les variables et fonctions
# sont partagées entre modules, d'où les avertissements SC2034 / SC2119 / SC2120 désactivés.

# ───────────────────────────── interface plein écran ─────────────────────────────
# Dans un vrai terminal, setup s'affiche comme une application : écran alternatif, flèches,
# espace pour cocher, Entrée pour valider. Ailleurs (curl | sh sans terminal, tests,
# BRAIN_PLAIN=1, TERM=dumb), on garde les questions numérotées ci-dessus.
TUI=0 STEP=0 STEPS=7 TUI_NOTE="" TQ=""
ESC=$(printf '\033') CR=$(printf '\r') DEL=$(printf '\177') BS=$(printf '\010') NL='
'
tui_start() {
  [ "$YES" = 0 ] && [ -z "${BRAIN_TTY:-}" ] && [ -z "${BRAIN_PLAIN:-}" ] || return 0
  [ -t 1 ] && [ "${TERM:-dumb}" != dumb ] && (: </dev/tty) 2>/dev/null && have stty && have dd || return 0
  TTY_STATE=$(stty -g </dev/tty) || return 0
  TUI=1
  if [ -n "${NO_COLOR:-}" ]; then HL=$(printf '\033[7m'); else HL="${B}${C}"; fi
  # shellcheck disable=SC2154 # _rc est affecté dans le trap lui-même
  trap '_rc=$?; tui_end; exit $_rc' EXIT
  trap 'tui_end; say "Interrompu : rien n'"'"'a été modifié."; exit 130' INT TERM
  TUI_ERR=$(mktemp "${TMPDIR:-/tmp}/brain-err.XXXXXX") && exec 4>&2 2>"$TUI_ERR"
  printf '\033[?1049h\033[?25l\033[2J'
  stty -icanon -echo min 1 time 0 </dev/tty
}
tui_end() {
  [ "$TUI" = 1 ] || return 0
  TUI=0
  stty "$TTY_STATE" </dev/tty 2>/dev/null || true
  printf '\033[?25h\033[?1049l'
  if [ -n "${TUI_ERR:-}" ]; then exec 2>&4 4>&-; cat "$TUI_ERR" >&2; rm -f "$TUI_ERR"; TUI_ERR=""; fi
  trap - INT TERM
}
tui_quit() { tui_end; say "Rien n'a été modifié."; exit 0; }

row() { printf '%s\033[K\n' "$*"; }
repeat() { _r="" _n=$2; while [ "$_n" -gt 0 ]; do _r="$_r$1" _n=$((_n - 1)); done; printf '%s' "$_r"; }
step_name() {
  case "$STEP" in 0) printf 'Démarrage' ;; 1) printf 'Agents' ;; 2) printf 'Charte' ;; 3) printf 'Mémoire' ;; 4) printf 'Synapse' ;;
    5) printf 'Skills' ;; 6) printf 'Hooks' ;; 7) printf 'Confirmation' ;; esac
}

# KEY ← up, down, left, right, enter, space, backspace, esc, all, quit, un chiffre, char
# KEYCH garde le caractère tapé (pour les champs texte).
read_key() {
  _k=$(dd bs=1 count=1 2>/dev/null </dev/tty; printf x)
  _k=${_k%x} KEYCH=$_k
  case "$_k" in
    "$ESC")
      stty min 0 time 1 </dev/tty
      _s=$(dd bs=1 count=2 2>/dev/null </dev/tty)
      stty min 1 time 0 </dev/tty
      case "$_s" in
        "[A" | OA) KEY=up ;; "[B" | OB) KEY=down ;; "[C" | OC) KEY=right ;; "[D" | OD) KEY=left ;;
        "") KEY=esc ;; *) KEY=other ;;
      esac ;;
    "$NL" | "$CR") KEY=enter ;;
    "$DEL" | "$BS") KEY=backspace ;;
    " ") KEY=space ;;
    k | K) KEY=up ;; j | J) KEY=down ;;
    a | A | t | T) KEY=all ;;
    q | Q) KEY=quit ;;
    [1-9]) KEY=$_k ;;
    "") KEY=other ;;
    *) KEY=char ;;
  esac
}

# Sépare « N/7 · question » : l'étape va dans la barre de progression.
tui_question() {
  TQ=$1
  case "$TQ" in [0-9]/[0-9]" · "*) STEP=${TQ%%/*} TQ=${TQ#*" · "} ;; esac
  while :; do case "$TQ" in " "*) TQ=${TQ# } ;; *) break ;; esac; done
}
tui_top() {
  _w=32 _f=$((STEP * 32 / STEPS))
  printf '\033[H'
  row ""
  row "  ${B}${C}◆ agent-brain${N}  ${D}configuration${N}"
  row "  ${G}$(repeat '━' "$_f")${N}${D}$(repeat '─' $((_w - _f)))${N}  ${D}étape $STEP/$STEPS · $(step_name)${N}"
  row ""
  row "  ${B}$TQ${N}"
  if [ -n "$TUI_NOTE" ]; then
    printf '%s\n' "$TUI_NOTE" | while IFS= read -r _l; do row "  ${D}$_l${N}"; done
  fi
  row ""
}
tui_bottom() { row ""; row "  ${D}$1${N}"; printf '\033[J'; }
back_hint() { [ "${CAN_BACK:-0}" = 1 ] && printf '← retour · '; return 0; }

opt_label() { _r=${1#*|}; printf '%s' "${_r%%|*}"; }
opt_hint() { _r=${1#*|}; case "$_r" in *"|"*) printf '%s' "${_r#*|}" ;; esac; }
nth() { _n=$1; shift; eval "printf '%s' \"\${$_n}\""; }
del_word() { _o=""; for _w in $1; do [ "$_w" = "$2" ] || _o="${_o:+$_o }$_w"; done; printf '%s' "$_o"; }

# tui_draw_choices OPTION... : dessine la liste (curseur _tc, mode _tm, cochés _tsel) et l'aide.
tui_draw_choices() {
  tui_top
  _ti=0
  for _to in "$@"; do
    _ti=$((_ti + 1)) _tid=${_to%%|*}
    if [ "$_tm" = multi ]; then
      if has_word "$_tsel" "$_tid"; then _tb="${G}◉${N}"; else _tb="${D}○${N}"; fi
    elif [ "$_ti" = "$_tc" ]; then _tb="${G}●${N}"; else _tb="${D}○${N}"; fi
    if [ "$_ti" = "$_tc" ]; then row "  ${C}❯${N} $_tb ${HL}$(opt_label "$_to")${N}"; else row "    $_tb $(opt_label "$_to")"; fi
  done
  _th=$(opt_hint "$(nth "$_tc" "$@")")
  row ""
  row "  ${D}${_th:+↳ $_th}${N}"
  if [ "$_tm" = multi ]; then
    tui_bottom "↑↓ naviguer · espace cocher · a tout/rien · $(back_hint)→ ou entrée valider · q quitter"
  else
    tui_bottom "↑↓ choisir · $(back_hint)→ ou entrée valider · q quitter"
  fi
}

# tui_toggle OPTION... : coche ou décoche l'option sous le curseur (mode multi seulement).
tui_toggle() {
  [ "$_tm" = multi ] || return 0
  _tid=$(nth "$_tc" "$@")
  _tid=${_tid%%|*}
  if has_word "$_tsel" "$_tid"; then _tsel=$(del_word "$_tsel" "$_tid"); else _tsel=$(add_word "$_tsel" "$_tid"); fi
}

# tui_toggle_all OPTION... : tout coche, ou tout décoche si tout l'était déjà (mode multi).
tui_toggle_all() {
  [ "$_tm" = multi ] || return 0
  _tall="" _tfull=1
  for _to in "$@"; do _tall="${_tall:+$_tall }${_to%%|*}"; has_word "$_tsel" "${_to%%|*}" || _tfull=0; done
  if [ "$_tfull" = 1 ]; then _tsel=""; else _tsel=$_tall; fi
}

# tui_choice_result OPTION... : affiche la réponse retenue (id choisi, ou ids cochés dans l'ordre).
tui_choice_result() {
  if [ "$_tm" = one ]; then
    _tr=$(nth "$_tc" "$@")
    printf '%s' "${_tr%%|*}"
    return 0
  fi
  _tr=""
  for _to in "$@"; do has_word "$_tsel" "${_to%%|*}" && _tr="${_tr:+$_tr }${_to%%|*}"; done
  printf '%s' "$_tr"
}

# tui_choose multi|one VAR "question" "défaut" "id|libellé[|détail]" ...
# Entrée ou → valide (NAV=next) ; ← revient à l'écran précédent sans rien changer (NAV=back).
tui_choose() {
  _tm=$1 _tv=$2 _tsel=$4
  tui_question "$3"
  shift 4
  _tn=$# _tc=1 _ti=0
  for _to in "$@"; do _ti=$((_ti + 1)); [ "$_tm" = one ] && [ "${_to%%|*}" = "$_tsel" ] && _tc=$_ti; done
  while :; do
    tui_draw_choices "$@"
    read_key
    case "$KEY" in
      up) _tc=$((_tc > 1 ? _tc - 1 : _tn)) ;;
      down) _tc=$((_tc < _tn ? _tc + 1 : 1)) ;;
      space) tui_toggle "$@" ;;
      all) tui_toggle_all "$@" ;;
      [1-9]) if [ "$KEY" -le "$_tn" ]; then _tc=$KEY; tui_toggle "$@"; fi ;;
      left) if [ "${CAN_BACK:-0}" = 1 ]; then NAV=back TUI_NOTE=""; return 0; fi ;;
      enter | right)
        _tr=$(tui_choice_result "$@")
        NAV=next TUI_NOTE=""
        eval "$_tv=\$_tr"
        return 0 ;;
      quit | esc) tui_quit ;;
    esac
  done
}

# tui_text VAR "question" "défaut" : petit éditeur de ligne.
# Champ vide : Entrée ou → garde la valeur actuelle, ← revient en arrière.
tui_text() {
  tui_question "$2"
  _buf=""
  printf '\033[?25h'
  while :; do
    tui_top
    row "  ${D}Valeur actuelle :${N} ${3:-${D}(vide)${N}}"
    row ""
    row "  ${C}›${N} $_buf"
    if [ -n "$_buf" ]; then
      tui_bottom "entrée valider · ⌫ effacer · « - » vide la valeur · ctrl-c quitter"
    else
      tui_bottom "tape une nouvelle valeur · $(back_hint)→ ou entrée garde la valeur actuelle · « - » la vide · ctrl-c quitter"
    fi
    printf '\033[3A\r  %s›%s %s' "${C}" "${N}" "$_buf"
    read_key
    case "$KEY" in
      enter) break ;;
      right) [ -z "$_buf" ] && break ;;
      left) if [ -z "$_buf" ] && [ "${CAN_BACK:-0}" = 1 ]; then printf '\033[?25l'; NAV=back TUI_NOTE=""; return 0; fi ;;
      backspace) _buf=${_buf%?} ;;
      esc) printf '\033[?25l'; tui_quit ;;
      up | down | other) ;;
      *) _buf="$_buf$KEYCH" ;;
    esac
  done
  printf '\033[?25l'
  _ans=$_buf
  [ -n "$_ans" ] || _ans=$3
  [ "$_ans" = "-" ] && _ans=""
  NAV=next TUI_NOTE=""
  eval "$1=\$_ans"
}

