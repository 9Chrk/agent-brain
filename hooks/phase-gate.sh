#!/bin/sh
# Hook PreToolUse (Write/Edit/MultiEdit/apply_patch) — AVERTISSEMENT. Signale l'écriture
# de front (*.tsx, *.vue, components/, ui/…) alors que la phase moteur n'est pas
# terminée (docs/plan/phases.md), que docs/design/DA.md n'est pas « status: validée »
# ou qu'il n'y a pas de maquettes. L'agent est prévenu, il n'est pas arrêté.
. "$(dirname "$0")/lib/common.sh"
ab_init phase-gate "$@"
ab_guard_start workflow
# Mode léger (petit projet) : pas de DA ni de maquettes exigées, rien à signaler.
ab_light_mode && exit 0

# is_front : vrai si le fichier relève du front (extension ou dossier).
is_front() {
  ab_in_list "$(ab_ext "$1")" "$(ab_conf FRONT_EXTENSIONS 'tsx jsx vue svelte css')" && return 0
  for _if_d in $(ab_conf FRONT_DIRS 'components views ui pages'); do
    case "$1" in */"$_if_d"/*) return 0 ;; esac
  done
  return 1
}

# current_phase : numéro de phase (frontmatter « phase: N » ou « Phase courante : N »).
current_phase() {
  _cp_f="$AB_PROJECT/docs/plan/phases.md"
  [ -f "$_cp_f" ] || return 1
  _cp=$(sed -n -E 's/^phase:[[:space:]]*([0-9]+).*/\1/p' "$_cp_f" | head -n 1)
  [ -n "$_cp" ] || _cp=$(sed -n -E 's/^.*[Pp]hase courante[^0-9]*([0-9]+).*/\1/p' "$_cp_f" | head -n 1)
  [ -n "$_cp" ] || return 1
  printf '%s' "$_cp"
}

# engine_done : vrai si la phase moteur est terminée (phase ≥ PHASE_FRONT_MIN, ou case
# « moteur » cochée dans une liste de tâches).
engine_done() {
  _ed=$(current_phase) && [ "$_ed" -ge "$(ab_conf PHASE_FRONT_MIN 2)" ] && return 0
  grep -Eiq '^[[:space:]]*[-*][[:space:]]+\[[xX]\].*(moteur|domaine|engine)' "$AB_PROJECT/docs/plan/phases.md" 2>/dev/null
}

# da_validated : vrai si docs/design/DA.md porte « status: validée ».
da_validated() {
  grep -Eiq '^status:[[:space:]]*(validée|validee|validated)' "$AB_PROJECT/docs/design/DA.md" 2>/dev/null
}

# has_mockups : vrai si un dossier de maquettes (MOCKUP_DIRS) contient au moins un fichier.
has_mockups() {
  for _hm in $(ab_conf MOCKUP_DIRS 'docs/design/maquettes docs/design/mockups'); do
    [ -n "$(ls -A "$AB_PROJECT/$_hm" 2>/dev/null)" ] && return 0
  done
  return 1
}

FRONT=$(ab_tool_files | while IFS= read -r f; do
  case "$f" in ("" | "$AB_PROJECT"/docs/*) continue ;; esac
  is_front "$f" && printf '%s' "$f" && break
done)
[ -n "$FRONT" ] || exit 0

ISSUES=""
engine_done || ISSUES="$ISSUES
- phase moteur non terminée (docs/plan/phases.md : phase $(current_phase || echo '?'), minimum $(ab_conf PHASE_FRONT_MIN 2)) ;"
da_validated || ISSUES="$ISSUES
- docs/design/DA.md absent ou pas « status: validée » ;"
has_mockups || ISSUES="$ISSUES
- aucune maquette ($(ab_conf MOCKUP_DIRS 'docs/design/maquettes')) ;"
[ -n "$ISSUES" ] || exit 0
ab_warn "tu écris du front (${FRONT#"$AB_PROJECT"/}) alors que :$ISSUES
On construit le moteur d'abord, puis DA + maquettes validées par l'utilisateur, puis le front. Reviens au moteur ou fais valider la DA, sauf si l'utilisateur t'a demandé explicitement ce front maintenant."
exit 0
