#!/bin/sh
# Hook PreToolUse (Bash) — BLOQUANT. Interdit les opérations git dangereuses :
# commit/push sur une branche principale, push forcé (sauf --force-with-lease hors
# branche principale), --no-verify, reset --hard / clean -f sans confirmation humaine,
# et toute attribution à une IA dans un message de commit, de tag ou de PR.
. "$(dirname "$0")/lib/common.sh"
ab_init git-guard "$@"
ab_guard_start security

CMD=$(ab_command)
[ -n "$CMD" ] || exit 0
BARE=$(ab_strip_quotes "$CMD")
PROTECTED=$(ab_conf_global PROTECTED_BRANCHES "main master")

# repo_dir : dossier du dépôt visé (option -C ou « cd X && » en tête), sinon le cwd.
repo_dir() {
  _rd=$(printf '%s' "$BARE" | sed -n -E 's/.*git[[:space:]]+-C[[:space:]]+([^[:space:];&|]+).*/\1/p' | head -n 1)
  [ -n "$_rd" ] || _rd=$(printf '%s' "$BARE" | sed -n -E 's/^[[:space:]]*cd[[:space:]]+([^[:space:];&|]+).*/\1/p')
  [ -n "$_rd" ] || { printf '%s' "$AB_CWD"; return; }
  _rd=$(ab_abspath "$_rd")
  [ -d "$_rd" ] && printf '%s' "$_rd" || printf '%s' "$AB_CWD"
}

# has_git : vrai si la commande (hors chaînes) invoque la sous-commande git donnée.
has_git() {
  printf '%s' "$BARE" | grep -Eq "(^|[;&|(\`[:space:]])git([[:space:]]+(-C[[:space:]]+[^[:space:]]+|-c[[:space:]]+[^[:space:]]+|--[a-z-]+(=[^[:space:]]+)?))*[[:space:]]+$1([[:space:]]|$)"
}

# is_protected : vrai si la branche figure dans PROTECTED_BRANCHES.
is_protected() {
  [ -n "$1" ] && ab_in_list "$1" "$PROTECTED"
}

# check_attribution : bloque toute mention d'une IA comme co-auteur ou générateur
# dans un commit, un tag, une note ou une PR (y compris via -F / --body-file).
check_attribution() {
  printf '%s' "$CMD" | grep -Eq '(git[[:space:]].*(commit|tag|notes|merge|rebase)|gh[[:space:]]+(pr|api|release))' || return 0
  _ca_text=$CMD
  for _ca_f in $(printf '%s' "$BARE" | sed -n -E 's/.*(-F|--file|--body-file)[[:space:]=]+([^[:space:];&|]+).*/\2/p'); do
    _ca_p=$(ab_abspath "$_ca_f")
    [ -f "$_ca_p" ] && _ca_text="$_ca_text
$(head -c 65536 "$_ca_p")"
  done
  _ca_ai=$(ab_conf_global AI_NAMES "claude|anthropic|codex|openai|gpt|gemini|copilot")
  if printf '%s' "$_ca_text" | grep -Eiq "co-authored-by:.*($_ca_ai|noreply@anthropic|noreply@openai)" ||
    printf '%s' "$_ca_text" | grep -Eiq "generated (with|by).{0,40}($_ca_ai)" ||
    printf '%s' "$_ca_text" | grep -Eiq '(claude\.ai/code|claude\.com/claude-code|chatgpt\.com/codex|claude-session:)'; then
    ab_block "attribution à une IA détectée (Co-Authored-By / « Generated with » / lien de session). Seuls des co-auteurs humains réels sont admis : retire la mention et réécris le message au nom du développeur."
  fi
}

# git_args : pour chaque segment de la commande qui invoque « git <sous-commande> »,
# affiche les arguments qui suivent la sous-commande (un segment par ligne).
git_args() {
  printf '%s\n' "$BARE" | sed -e 's/&&/\
/g' -e 's/||/\
/g' -e 's/[;|]/\
/g' |
    sed -n -E "s/^.*(^|[[:space:](\`])git([[:space:]]+-[Cc][[:space:]]+[^[:space:]]+|[[:space:]]+--[a-z-]+(=[^[:space:]]+)?)*[[:space:]]+$1([[:space:]]+(.*))?$/ \5/p"
}

# check_push : push vers une branche protégée ou push forcé (hors --force-with-lease).
check_push() {
  git_args push | while IFS= read -r _cp_args; do
    _cp_n=0
    _cp_dest=""
    for _cp_tok in $_cp_args; do
      case "$_cp_tok" in -*) continue ;; esac
      _cp_n=$((_cp_n + 1))
      [ "$_cp_n" -ge 2 ] || continue
      case "$_cp_tok" in +*) echo "force" ;; esac
      _cp_dest="$_cp_dest ${_cp_tok##*:}"
    done
    printf '%s' "$_cp_args" | grep -Eq '(^|[[:space:]])(--force|-[a-zA-Z]*f[a-zA-Z]*)([[:space:]]|$)' && echo "force"
    for _cp_b in ${_cp_dest:-$1}; do
      _cp_b=${_cp_b#+}
      _cp_b=${_cp_b#refs/heads/}
      [ "$_cp_b" = HEAD ] && _cp_b=$1
      is_protected "$_cp_b" && echo "protected $_cp_b"
    done
  done
}

# check_branch_ops : commit sur branche principale, push vers une branche principale ou forcé.
check_branch_ops() {
  _cb_dir=$(repo_dir)
  _cb_cur=$(git -C "$_cb_dir" rev-parse --abbrev-ref HEAD 2>/dev/null)
  if has_git commit; then
    is_protected "$_cb_cur" &&
      ab_block "commit direct sur « $_cb_cur » interdit. Crée une branche (git switch -c <sujet>) puis ouvre une pull request."
  fi
  has_git push || return 0
  _cb_res=$(check_push "$_cb_cur")
  case "$_cb_res" in
    *protected*) ab_block "push vers « $(printf '%s' "$_cb_res" | sed -n 's/^protected //p' | head -n 1) » interdit : on ne merge sur la branche principale que via une pull request." ;;
    *force*) ab_block "push forcé interdit. Si la réécriture est légitime sur ta branche, utilise --force-with-lease." ;;
  esac
}

# check_bypass_and_destructive : --no-verify, commit -n, reset --hard, clean -f.
check_bypass_and_destructive() {
  # --no-verify ne compte que dans un segment qui lance git (pas dans un grep, un echo ou un heredoc).
  if printf '%s\n' "$BARE" | sed -e 's/&&/\
/g' -e 's/||/\
/g' -e 's/[;|(]/\
/g' | grep -Eq -- '^[[:space:]]*((sudo|env|command)[[:space:]]+([A-Za-z_]+=[^[:space:]]*[[:space:]]+)*)?git[[:space:]].*--no-verify' ||
    (has_git commit && printf '%s' "$BARE" | grep -Eq 'commit([[:space:]]+[^;&|]*)?[[:space:]]-n([[:space:]]|$)'); then
    ab_block "--no-verify interdit : les vérifications (hooks git) ne se contournent pas. Corrige la cause de l'échec."
  fi
  _bd=""
  has_git reset && printf '%s' "$BARE" | grep -Eq 'reset[[:space:]].*--hard' && _bd="git reset --hard"
  has_git clean && printf '%s' "$BARE" | grep -Eq 'clean[[:space:]]+(-[a-zA-Z]*f|.*--force)' && _bd="git clean -f"
  printf '%s' "$BARE" | grep -Eq 'git[[:space:]]+(checkout|restore)[[:space:]]+(--[[:space:]]+)?\.([[:space:]]|$)' && _bd="git checkout/restore ."
  [ -n "$_bd" ] || return 0
  if [ "$AB_CLIENT" = claude ]; then
    # Claude Code : on demande la confirmation explicite de l'humain.
    printf '{"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"ask","permissionDecisionReason":%s}}\n' \
      "$(ab_json_str "agent-brain/git-guard : « $_bd » détruit du travail non sauvegardé. Confirmation humaine requise.")"
    exit 0
  fi
  ab_block "« $_bd » détruit du travail non sauvegardé : demande à l'utilisateur de le lancer lui-même s'il le confirme."
}

check_attribution
check_bypass_and_destructive
check_branch_ops
exit 0
