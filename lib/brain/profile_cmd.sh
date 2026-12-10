# shellcheck shell=sh disable=SC2034
# Préréglages de profil : écran « point de départ » du premier setup et commande brain profile.
# Module de brain : sourcé par le script brain, pas exécuté seul.

# preset_file NOM : chemin du préréglage profiles/NOM.conf.
preset_file() { printf '%s/profiles/%s.conf' "$AGENTS_HOME" "$1"; }

# preset_names : noms des préréglages disponibles (profiles/*.conf), un par ligne.
preset_names() {
  for _pn in "$AGENTS_HOME"/profiles/*.conf; do
    [ -f "$_pn" ] || continue
    _pn=${_pn##*/}
    printf '%s\n' "${_pn%.conf}"
  done
}

# preset_label FICHIER : libellé lisible tiré de la première ligne (« # Profil « X » : … »).
preset_label() { sed -n '1{s/^# Profil //;p;q;}' "$1"; }

# apply_preset NOM : repart des valeurs par défaut puis charge le préréglage (custom = défauts seuls).
apply_preset() {
  defaults
  PRESET=$1
  [ "$1" = custom ] || {
    [ -f "$(preset_file "$1")" ] || die "préréglage inconnu : $1 (brain profile list)"
    # shellcheck disable=SC1090
    . "$(preset_file "$1")"
  }
  derive_setup_vars
}

# derive_setup_vars : variables d'écran du questionnaire déduites de HOOKS (SYN, HK).
derive_setup_vars() {
  SYN=no HK=""
  has_word "$HOOKS" synapse && SYN=yes
  for _dv in format guards; do has_word "$HOOKS" "$_dv" && HK=$(add_word "$HK" "$_dv"); done
  return 0
}

# screen_preset : premier écran d'un premier lancement ; pré-remplit tous les écrans suivants.
# Entrée = « Dev complet » en interactif ; avec --yes, les valeurs par défaut (sur mesure).
screen_preset() {
  [ "${SETUP_FIRST_RUN:-0}" = 1 ] || { SHOWN=0; return 0; }
  _sp_def=dev-complet
  [ "$YES" = 0 ] || _sp_def=custom
  [ -f "$(preset_file "$_sp_def")" ] || _sp_def=custom
  _sp=${PRESET:-$_sp_def}
  choose_one _sp "0/7 · Par où commencer ? (tout reste modifiable aux écrans suivants)" "$_sp" \
    "dev-complet|Dev complet (recommandé) : méthode, mémoire technique, Synapse et garde-fous" \
    "minimal|Découverte : charte de base et quelques skills, sans Obsidian ni Synapse" \
    "complet|Tout inclus : tous les modules, deux coffres, Synapse et MCP" \
    "custom|Sur mesure : partir des valeurs par défaut"
  [ "$NAV" != back ] || return 0
  apply_preset "$_sp"
}

# cmd_profile : brain profile [list | show | use NOM] [--dry-run] [--profile FICHIER].
cmd_profile() {
  _cp_sub="" _cp_name=""
  while [ $# -gt 0 ]; do
    case "$1" in
      --dry-run | -n) DRY=1 ;;
      --no-hooks) NOHOOKS=1 ;;
      --profile) [ $# -ge 2 ] || die "--profile attend un fichier"; PROFILE=$2; shift ;;
      --profile=*) PROFILE=${1#--profile=} ;;
      -h | --help) _cp_sub=help ;;
      -*) die "option inconnue : $1 (brain profile help)" ;;
      *) if [ -z "$_cp_sub" ]; then _cp_sub=$1; elif [ -z "$_cp_name" ]; then _cp_name=$1; else die "argument en trop : $1"; fi ;;
    esac
    shift
  done
  case "${_cp_sub:-show}" in
    list) profile_list ;;
    show) profile_show ;;
    use) [ -n "$_cp_name" ] || die "brain profile use attend un nom (brain profile list)"; profile_use "$_cp_name" ;;
    help) say "Usage : brain profile [list | show | use <nom>] [--dry-run]" ;;
    *) die "sous-commande inconnue : $_cp_sub (list, show, use)" ;;
  esac
}

# profile_list : liste les préréglages, en marquant celui d'où vient le profil actif.
profile_list() {
  _pl_active=""
  load_profile && _pl_active=${PRESET:-}
  title "Préréglages (profiles/)"
  preset_names | while IFS= read -r _pl; do
    if [ "$_pl" = "$_pl_active" ]; then _pl_m="${G}●${N}"; else _pl_m=" "; fi
    printf '  %s %s%-12s%s %s\n' "$_pl_m" "$B" "$_pl" "$N" "$(preset_label "$(preset_file "$_pl")")"
  done
  say "${D}  brain profile use <nom> : bascule le profil actif puis réapplique.${N}"
}

# profile_show : affiche le profil actif (chemin, préréglage d'origine, récapitulatif).
profile_show() {
  load_profile || die "aucun profil ($(tilde "$PROFILE")) : brain setup ou brain profile use <nom>"
  normalize
  printf '%sProfil%s %s%s\n' "$B" "$N" "$(tilde "$PROFILE")" "${PRESET:+ (préréglage : $PRESET)}"
  summary
}

# profile_use NOM : remplace le profil actif par un préréglage (ancien profil sauvegardé) et l'applique.
profile_use() {
  [ -f "$(preset_file "$1")" ] || die "préréglage inconnu : $1 (brain profile list)"
  apply_preset "$1"
  normalize
  if [ "$DRY" = 1 ]; then
    say "${D}[dry-run] basculerait $(tilde "$PROFILE") sur le préréglage $1${N}"
    build_charter; setup_da; build_skills; setup_vaults; setup_mcp; setup_hooks
    return 0
  fi
  if [ -f "$PROFILE" ]; then cp "$PROFILE" "$PROFILE.bak-$STAMP" && ok "ancien profil sauvegardé : $(tilde "$PROFILE.bak-$STAMP")"; fi
  save_profile
  cmd_apply
}
