# shellcheck shell=sh disable=SC2034,SC2119,SC2120
# Affichage (couleurs, messages) et questions au clavier en mode ligne.
# Module de brain : sourcé par le script brain, pas exécuté seul. Les variables et fonctions
# sont partagées entre modules, d'où les avertissements SC2034 / SC2119 / SC2120 désactivés.

# ───────────────────────────── affichage ─────────────────────────────
# C : accent mauve · G : bleu (coché, réussi, progression). Couleurs exactes en 24 bits si le
# terminal l'annonce, sinon palette 256 couleurs, sinon couleurs de base.
if [ -t 1 ] && [ -z "${NO_COLOR:-}" ]; then
  B=$(printf '\033[1m') D=$(printf '\033[2m') Y=$(printf '\033[33m') R=$(printf '\033[31m') N=$(printf '\033[0m')
  case "${COLORTERM:-}:${TERM:-}" in
    truecolor:* | 24bit:*) C=$(printf '\033[38;2;180;142;240m') G=$(printf '\033[38;2;110;168;255m') ;;
    *:*256color* | *:xterm-kitty | *:alacritty | *:wezterm) C=$(printf '\033[38;5;141m') G=$(printf '\033[38;5;75m') ;;
    *) C=$(printf '\033[35m') G=$(printf '\033[34m') ;;
  esac
else
  B="" D="" G="" Y="" R="" C="" N=""
fi
say()  { printf '%s\n' "$*"; }
ok()   { printf '%s✓%s %s\n' "$G" "$N" "$*"; }
skip() { printf '%s·%s %s\n' "$D" "$N" "$*"; }
warn() { printf '%s⚠%s %s\n' "$Y" "$N" "$*" >&2; WARNINGS="${WARNINGS}  - $*
"; }
die()  { tui_end; printf '%s✗%s %s\n' "$R" "$N" "$*" >&2; exit 1; }
title() { printf '\n%s%s%s\n' "$B$C" "$*" "$N"; }

# Exécute une commande, ou l'affiche seulement en --dry-run.
run() {
  if [ "$DRY" = 1 ]; then printf '%s[dry-run]%s %s\n' "$D" "$N" "$*"; else "$@"; fi
}

has_word() { case " $1 " in *" $2 "*) return 0 ;; *) return 1 ;; esac; }
add_word() { if has_word "$1" "$2"; then printf '%s' "$1"; else printf '%s' "${1:+$1 }$2"; fi; }
# shellcheck disable=SC2088 # « ~ » littéral voulu : chemin affiché ou motif à reconnaître
tilde() { case "$1" in "$HOME"/*) printf '~/%s' "${1#"$HOME"/}" ;; "$HOME") printf '~' ;; *) printf '%s' "$1" ;; esac; }
# shellcheck disable=SC2088 # « ~ » littéral voulu : chemin affiché ou motif à reconnaître
expand_path() { case "$1" in "~") printf '%s' "$HOME" ;; "~/"*) printf '%s/%s' "$HOME" "${1#\~/}" ;; *) printf '%s' "$1" ;; esac; }
have() { command -v "$1" >/dev/null 2>&1; }

# ───────────────────────────── lecture clavier ─────────────────────────────
TTY=/dev/stdin
if [ ! -t 0 ] && (: </dev/tty) 2>/dev/null; then TTY=/dev/tty; fi # curl … | sh : on lit le clavier
TTY=${BRAIN_TTY:-$TTY}
ask_raw() { # ask_raw VAR : lit une ligne au clavier
  [ "${TTY_OPEN:-0}" = 1 ] || { exec 3<"$TTY"; TTY_OPEN=1; }
  if ! IFS= read -r _line <&3; then die "entrée fermée : relance avec --yes ou dans un terminal"; fi
  eval "$1=\$_line"
}

# choose_multi VAR "question" "ids cochés par défaut" "id|libellé" ...
choose_multi() {
  _var=$1 _q=$2 _def=$3
  shift 3
  if [ "$YES" = 1 ]; then eval "$_var=\$_def"; return; fi
  if [ "$TUI" = 1 ]; then tui_choose multi "$_var" "$_q" "$_def" "$@"; return 0; fi
  while :; do
    printf '\n%s%s%s\n' "$B" "$_q" "$N"
    _i=0 _all=""
    for _o in "$@"; do
      _i=$((_i + 1)) _id=${_o%%|*} _lb=$(opt_label "$_o")
      _all="${_all:+$_all }$_id"
      if has_word "$_def" "$_id"; then _m="${G}x${N}"; else _m=" "; fi
      printf '  %2d) [%s] %s\n' "$_i" "$_m" "$_lb"
    done
    printf '%s  Numéros séparés par des espaces, « tout », « rien », ou Entrée pour garder les cases cochées : %s' "$D" "$N"
    ask_raw _ans
    case "$_ans" in
      "") _res=$_def ;;
      tout | all | '*') _res=$_all ;;
      rien | none | 0) _res="" ;;
      *)
        _res="" _bad=0
        for _n in $_ans; do
          case "$_n" in *[!0-9]* | "") _bad=1; break ;; esac
          if [ "$_n" -lt 1 ] || [ "$_n" -gt "$_i" ]; then _bad=1; break; fi
          _k=0
          for _o in "$@"; do _k=$((_k + 1)); [ "$_k" = "$_n" ] && _res=$(add_word "$_res" "${_o%%|*}"); done
        done
        if [ "$_bad" = 1 ]; then say "  ${Y}Réponse invalide, recommence.${N}"; continue; fi
        ;;
    esac
    eval "$_var=\$_res"
    return
  done
}

# choose_one VAR "question" "id par défaut" "id|libellé" ...
choose_one() {
  _var=$1 _q=$2 _def=$3
  shift 3
  if [ "$YES" = 1 ]; then eval "$_var=\$_def"; return; fi
  if [ "$TUI" = 1 ]; then tui_choose one "$_var" "$_q" "$_def" "$@"; return 0; fi
  while :; do
    printf '\n%s%s%s\n' "$B" "$_q" "$N"
    _i=0 _dn=1
    for _o in "$@"; do
      _i=$((_i + 1))
      if [ "${_o%%|*}" = "$_def" ]; then _m="${G}●${N}" _dn=$_i; else _m=" "; fi
      printf '  %2d) %s %s\n' "$_i" "$_m" "$(opt_label "$_o")"
    done
    printf '%s  Numéro (Entrée = %s) : %s' "$D" "$_dn" "$N"
    ask_raw _ans
    [ -n "$_ans" ] || _ans=$_dn
    case "$_ans" in *[!0-9]*) say "  ${Y}Réponse invalide.${N}"; continue ;; esac
    if [ "$_ans" -ge 1 ] && [ "$_ans" -le "$_i" ]; then
      _k=0
      for _o in "$@"; do _k=$((_k + 1)); [ "$_k" = "$_ans" ] && eval "$_var=\${_o%%|*}"; done
      return 0
    fi
    say "  ${Y}Réponse invalide.${N}"
  done
}

# ask_text VAR "question" "défaut"
ask_text() {
  if [ "$YES" = 1 ]; then eval "$1=\$3"; return; fi
  if [ "$TUI" = 1 ]; then tui_text "$@"; return 0; fi
  printf '\n%s%s%s\n%s  (Entrée = %s) : %s' "$B" "$2" "$N" "$D" "${3:-vide}" "$N"
  ask_raw _ans
  [ -n "$_ans" ] || _ans=$3
  [ "$_ans" = "-" ] && _ans=""
  eval "$1=\$_ans"
}

