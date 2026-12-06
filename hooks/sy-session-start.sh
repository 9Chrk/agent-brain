#!/bin/sh
# Hook SessionStart (Claude Code et Codex) — contexte, jamais bloquant.
# 1. Synchronise le cerveau partagé en arrière-plan (git pull --ff-only, sans commit), puis
#    recompose charte et skills (`brain apply --no-hooks`) si des commits sont arrivés.
# 2. Injecte un court contexte : fiche Synapse (`sy context`), branche et état git,
#    phase courante, statut de la DA, présence de docs/plan/, projet exempté ou non.
. "$(dirname "$0")/lib/common.sh"
ab_init sy-session-start "$@"
AB_EVENT=${AB_EVENT:-SessionStart}
[ -n "${SY_CHILD:-}${KB_CAPTURE_CHILD:-}" ] && exit 0
ab_skipped && exit 0

# pull_and_apply : avance rapide de ~/.agents ; si des commits sont arrivés et qu'un profil brain
# existe, recompose la charte et les skills avec `brain apply --no-hooks`. La fusion des hooks
# reste une action humaine (self-protect) : un changement de gabarit de hooks attend `brain apply`.
pull_and_apply() {
  _sb_before=$(git -C "$AGENTS_HOME" rev-parse HEAD 2>/dev/null) || return 0
  ab_timeout 20 git -C "$AGENTS_HOME" pull --ff-only --quiet || return 0
  [ "$(git -C "$AGENTS_HOME" rev-parse HEAD 2>/dev/null)" != "$_sb_before" ] || return 0
  [ -f "$AGENTS_HOME/brain" ] || return 0
  [ -f "${BRAIN_PROFILE:-${XDG_CONFIG_HOME:-$HOME/.config}/agent-brain/profile.conf}" ] || return 0
  export AGENTS_HOME # sous-shell d'arrière-plan : n'affecte pas le hook
  ab_timeout 60 sh "$AGENTS_HOME/brain" apply --no-hooks
}

# sync_brain : lance pull_and_apply en arrière-plan, silencieusement, sans retarder la session.
sync_brain() {
  [ "${AGENT_BRAIN_NO_PULL:-0}" = 1 ] && return 0
  git -C "$AGENTS_HOME" rev-parse --git-dir >/dev/null 2>&1 || return 0
  (pull_and_apply >/dev/null 2>&1 &) >/dev/null 2>&1
}

# sy_context : fiche projet fournie par Synapse, si le binaire est installé.
sy_context() {
  _sc_sy="${SY_BIN:-sy}"
  if ! command -v "$_sc_sy" >/dev/null 2>&1; then
    for _sc_c in "$HOME/.local/bin/sy" "$HOME/.cargo/bin/sy"; do
      [ -x "$_sc_c" ] && _sc_sy="$_sc_c" && break
    done
  fi
  command -v "$_sc_sy" >/dev/null 2>&1 || [ -x "$_sc_sy" ] || return 0
  _sc_out=$(printf '%s' "$AB_PAYLOAD" | ab_timeout 10 "$_sc_sy" context --hook 2>/dev/null)
  case "$_sc_out" in
    '{'*) ab_json .hookSpecificOutput.additionalContext "$_sc_out" ;;
    *) printf '%s\n' "$_sc_out" ;;
  esac
}

# project_status : état du projet courant (git, exemption, phase, DA, plan).
project_status() {
  git -C "$AB_PROJECT" rev-parse --git-dir >/dev/null 2>&1 || return 0
  echo "## agent-brain — $(basename "$AB_PROJECT")"
  echo "- Branche : $(git -C "$AB_PROJECT" rev-parse --abbrev-ref HEAD 2>/dev/null)"
  _ps_st=$(git -C "$AB_PROJECT" status --short 2>/dev/null)
  if [ -n "$_ps_st" ]; then
    echo "- Modifications en cours ($(printf '%s\n' "$_ps_st" | wc -l | tr -d ' ')) :"
    printf '%s\n' "$_ps_st" | head -n 10 | sed 's/^/    /'
  else
    echo "- Arbre de travail propre."
  fi
  if ab_exempt; then
    echo "- Projet EXEMPTÉ (.agent-brain/exempt) : seules les règles de sécurité s'appliquent."
    return 0
  fi
  _ps_ph=$(sed -n -E 's/^phase:[[:space:]]*([0-9]+).*/\1/p' "$AB_PROJECT/docs/plan/phases.md" 2>/dev/null | head -n 1)
  if [ -d "$AB_PROJECT/docs/plan" ]; then
    _ps_mode=""
    ab_light_mode && _ps_mode=" (mode léger : Cadrage → Moteur → Livraison, sans DA ni maquettes)"
    echo "- Plan : docs/plan/ présent ; phase courante : ${_ps_ph:-non renseignée}${_ps_mode}. Lis docs/plan/ avant d'agir."
  else
    echo "- Plan : docs/plan/ absent (si c'est un vrai projet, propose de le créer)."
  fi
  if [ -f "$AB_PROJECT/docs/design/DA.md" ]; then
    _ps_da=$(sed -n -E 's/^status:[[:space:]]*(.*)$/\1/p' "$AB_PROJECT/docs/design/DA.md" | head -n 1)
    echo "- DA : docs/design/DA.md, statut « ${_ps_da:-non renseigné} »."
  else
    echo "- DA : aucune (docs/design/DA.md absent ; pas de front avant sa validation)."
  fi
  [ -f "$AB_PROJECT/AGENTS.md" ] || echo "- AGENTS.md de projet absent : propose de le générer (CMD_CHECK compris)."
}

sync_brain
CONTEXT=$(
  sy_context
  project_status
)
[ -n "$CONTEXT" ] || exit 0
ab_context "$CONTEXT"
exit 0
