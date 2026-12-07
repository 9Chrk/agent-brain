# shellcheck shell=sh disable=SC2034,SC2119,SC2120,SC2016
# Commandes projet : brain project check | exempt | skip.
# Module de brain : sourcé par le script brain, pas exécuté seul.

# proj_dir [DIR] : résout le dossier cible du projet (argument, sinon racine git, sinon pwd).
proj_dir() {
  if [ -n "${1:-}" ]; then
    (cd "$1" 2>/dev/null && pwd) || die "dossier introuvable : $1"
  else
    git rev-parse --show-toplevel 2>/dev/null || pwd
  fi
}

# proj_conf KEY [DEFAULT] : lit une clé hooks.conf (projet > utilisateur > global > défaut).
proj_conf() {
  _pc_v=$(read_conf_val "$PD/.agent-brain/hooks.conf" "$1" "")
  [ -n "$_pc_v" ] || _pc_v=$(read_conf_val "$BRAIN_CONFIG_DIR/hooks.conf" "$1" "")
  [ -n "$_pc_v" ] || _pc_v=$(read_conf_val "$AGENTS_HOME/hooks/hooks.conf" "$1" "")
  printf '%s' "${_pc_v:-${2:-}}"
}

# proj_exempt_paths : lit EXEMPT_PATHS (utilisateur > brain.conf > global).
proj_exempt_paths() {
  _pep=$(read_conf_val "$BRAIN_CONFIG_DIR/hooks.conf" EXEMPT_PATHS "")
  [ -n "$_pep" ] || _pep=$(read_conf_val "$BRAIN_CONF" EXEMPT_PATHS "")
  [ -n "$_pep" ] || _pep=$(read_conf_val "$AGENTS_HOME/hooks/hooks.conf" EXEMPT_PATHS "")
  printf '%s' "$_pep"
}

# proj_is_exempt DIR : vrai si .agent-brain/exempt existe ou si EXEMPT_PATHS correspond.
proj_is_exempt() {
  [ -f "$1/.agent-brain/exempt" ] && return 0
  _pie_ifs=$IFS
  IFS=:
  for _pie_p in $(proj_exempt_paths); do
    # shellcheck disable=SC2254
    case "$1/" in $_pie_p) IFS=$_pie_ifs; return 0 ;; esac
  done
  IFS=$_pie_ifs
  return 1
}

# proj_light_mode DIR : vrai si docs/plan/phases.md déclare mode: leger|léger|light.
proj_light_mode() {
  _plm=$(sed -n -E '1,/^---[[:space:]]*$/{s/^mode:[[:space:]]*([^[:space:]]+).*/\1/p;}' \
    "$1/docs/plan/phases.md" 2>/dev/null | head -n 1)
  case "$_plm" in leger | léger | light) return 0 ;; esac
  return 1
}

# proj_check_cmd DIR : cherche CMD_CHECK (AGENTS.md, justfile, Makefile, scripts/check.sh, package.json).
proj_check_cmd() {
  if [ -f "$1/AGENTS.md" ]; then
    _pcc=$(grep -E 'CMD_CHECK[[:space:]]*[:=]' "$1/AGENTS.md" | grep -v '{{' | head -n 1 || true)
    if [ -n "$_pcc" ]; then
      case "$_pcc" in
        *'`'*) printf '%s' "$_pcc" | sed -n 's/^[^`]*`\([^`]*\)`.*/\1/p' ;;
        *) printf '%s' "$_pcc" | sed -E 's/.*CMD_CHECK[[:space:]]*[:=][[:space:]]*//' ;;
      esac
      return 0
    fi
    _pcc=$(grep -Ei '(vérification complète|verification complete|lint / build / typecheck)[^`]*`[^`{]+`' "$1/AGENTS.md" |
      head -n 1 | sed -n 's/^[^`]*`\([^`]*\)`.*/\1/p' || true)
    [ -n "$_pcc" ] && { printf '%s' "$_pcc"; return 0; }
  fi
  for _pcc_j in justfile Justfile .justfile; do
    grep -Eq '^check:' "$1/$_pcc_j" 2>/dev/null && { printf 'just check'; return 0; }
  done
  grep -Eq '^check:' "$1/Makefile" 2>/dev/null && { printf 'make check'; return 0; }
  [ -f "$1/scripts/check.sh" ] && { printf 'sh scripts/check.sh'; return 0; }
  grep -Eq '"check"[[:space:]]*:' "$1/package.json" 2>/dev/null && { printf 'npm run -s check'; return 0; }
  return 1
}

# proj_oversized DIR MAX_LINES CODE_EXTS : liste « chemin:lignes » des fichiers dépassant le seuil.
proj_oversized() {
  _po_dir=$1 _po_max=$2 _po_exts=" $3 "
  find "$_po_dir" \( -name .git -o -name node_modules -o -name target -o -name dist \
    -o -name build -o -name .venv -o -name vendor -o -name .next \) -prune -o -type f -print |
    LC_ALL=C sort | while IFS= read -r _po_f; do
      _po_b=${_po_f##*/}
      case "$_po_b" in *.lock | package-lock.json | pnpm-lock.yaml) continue ;; esac
      case "$_po_b" in *.*) _po_ext=$(printf '%s' "${_po_b##*.}" | tr '[:upper:]' '[:lower:]') ;; *) continue ;; esac
      case "$_po_exts" in *" $_po_ext "*) ;; *) continue ;; esac
      _po_n=$(wc -l <"$_po_f" 2>/dev/null | tr -d ' ')
      if [ "${_po_n:-0}" -gt "$_po_max" ]; then
        printf '%s:%s\n' "${_po_f#"$_po_dir"/}" "$_po_n"
      fi
    done
}

# proj_meta_info : affiche exemption, dérogations .agent-brain/skip et hooks globaux.
proj_meta_info() {
  if [ -f "$PD/.agent-brain/exempt" ]; then
    _pm_r=$(tr '\n' ' ' <"$PD/.agent-brain/exempt" | sed 's/^[[:space:]]*//; s/[[:space:]]*$//')
    skip "Exemption : .agent-brain/exempt${_pm_r:+ ($_pm_r)}"
  elif proj_is_exempt "$PD"; then
    skip "Exemption : correspond à EXEMPT_PATHS"
  else
    skip "Exemption : non (cadre actif)"
  fi
  if [ -s "$PD/.agent-brain/skip" ]; then
    skip "Dérogations (.agent-brain/skip) : $(grep -cv '^[[:space:]]*$' "$PD/.agent-brain/skip" || true) ligne(s)"
    sed '/^[[:space:]]*$/d; s/^/    /' "$PD/.agent-brain/skip"
  fi
  _pm_hk=0
  for _pm_f in "$CLAUDE_HOME/settings.json" "$CODEX_DIR/hooks.json"; do
    [ -f "$_pm_f" ] || continue
    _pm_c=$(grep -c "$AGENTS_HOME/hooks/\|/\.agents/hooks/" "$_pm_f" 2>/dev/null || true)
    _pm_hk=$((_pm_hk + ${_pm_c:-0}))
  done
  skip "Hooks brain actifs globalement : $_pm_hk"
}

# proj_check_docs : vérifie AGENTS.md/CLAUDE.md, CMD_CHECK, phases.md et DA.md ; met à jour _pc_pass/_pc_tot.
proj_check_docs() {
  _pc_tot=$((_pc_tot + 1))
  if [ -f "$PD/AGENTS.md" ] && { [ -e "$PD/CLAUDE.md" ] || [ -L "$PD/CLAUDE.md" ]; }; then
    ok "AGENTS.md et CLAUDE.md présents"; _pc_pass=$((_pc_pass + 1))
  else
    printf '  %s✗%s AGENTS.md ou CLAUDE.md absent\n' "$R" "$N"
  fi
  _pc_tot=$((_pc_tot + 1))
  if _pc_cmd=$(proj_check_cmd "$PD"); then
    ok "CMD_CHECK détecté : $_pc_cmd"; _pc_pass=$((_pc_pass + 1))
  else
    printf '  %s✗%s Aucune commande CMD_CHECK trouvée (AGENTS.md, just/make check, scripts/check.sh)\n' "$R" "$N"
  fi
  _pc_tot=$((_pc_tot + 1))
  _pc_light=0
  if [ -f "$PD/docs/plan/phases.md" ]; then
    _pc_ph=$(sed -n -E 's/^phase:[[:space:]]*([0-9]+).*/\1/p' "$PD/docs/plan/phases.md" | head -n 1)
    if proj_light_mode "$PD"; then _pc_light=1; _pc_lm=" (mode léger)"; else _pc_lm=""; fi
    ok "docs/plan/phases.md présent (phase ${_pc_ph:-?}$_pc_lm)"; _pc_pass=$((_pc_pass + 1))
  else
    printf '  %s✗%s docs/plan/phases.md absent\n' "$R" "$N"
  fi
  if [ "$_pc_light" = 1 ]; then
    skip "docs/design/DA.md non exigée en mode léger"; return 0
  fi
  _pc_tot=$((_pc_tot + 1))
  if [ -f "$PD/docs/design/DA.md" ] && grep -Eiq '^status:[[:space:]]*(validée|validee|validated)' "$PD/docs/design/DA.md" 2>/dev/null; then
    ok "docs/design/DA.md validée"; _pc_pass=$((_pc_pass + 1))
  elif [ -f "$PD/docs/design/DA.md" ]; then
    printf '  %s✗%s docs/design/DA.md présente mais pas « status: validée »\n' "$R" "$N"
  else
    printf '  %s✗%s docs/design/DA.md absent\n' "$R" "$N"
  fi
}

# proj_check [DIR] : audite en lecture seule la conformité du projet au cadre agent-brain.
proj_check() {
  _pc_dir_arg=""
  while [ $# -gt 0 ]; do
    case "$1" in
      -C | --dir) [ $# -ge 2 ] || die "$1 attend un dossier"; _pc_dir_arg=$2; shift ;;
      --dir=*) _pc_dir_arg=${1#--dir=} ;;
      -h | --help) say "Usage : brain project check [dossier]"; return 0 ;;
      *) [ -z "$_pc_dir_arg" ] || die "argument inattendu : $1"; _pc_dir_arg=$1 ;;
    esac
    shift
  done
  PD=$(proj_dir "$_pc_dir_arg")
  title "Audit du projet : $(tilde "$PD")"
  proj_meta_info
  if proj_is_exempt "$PD"; then
    ok "Projet exempté : seuls les gardes de sécurité restent actifs."
    return 0
  fi
  _pc_pass=0 _pc_tot=0
  proj_check_docs
  _pc_max=$(proj_conf MAX_FILE_LINES 300)
  _pc_exts=$(proj_conf CODE_EXTENSIONS "rs ts tsx js jsx mjs cjs py go sh bash vue svelte java kt swift c h cpp hpp cs rb php")
  _pc_over=$(proj_oversized "$PD" "$_pc_max" "$_pc_exts")
  _pc_tot=$((_pc_tot + 1))
  if [ -z "$_pc_over" ]; then
    ok "Tailles des fichiers conformes (≤ $_pc_max lignes)"; _pc_pass=$((_pc_pass + 1))
  else
    _pc_oc=$(printf '%s\n' "$_pc_over" | wc -l | tr -d ' ')
    printf '  %s✗%s %s fichier(s) > %s lignes :\n' "$R" "$N" "$_pc_oc" "$_pc_max"
    printf '%s\n' "$_pc_over" | head -n 5 | sed 's/^/    /'
  fi
  say ""; say "Score : $_pc_pass/$_pc_tot"
  [ "$_pc_pass" -eq "$_pc_tot" ]
}

# proj_exempt [OPTIONS] "raison" : crée ou supprime .agent-brain/exempt.
proj_exempt() {
  _pe_rm=0 _pe_dir="" _pe_reason=""
  while [ $# -gt 0 ]; do
    case "$1" in
      --remove) _pe_rm=1 ;;
      -C | --dir) [ $# -ge 2 ] || die "$1 attend un dossier"; _pe_dir=$2; shift ;;
      --dir=*) _pe_dir=${1#--dir=} ;;
      -n | --dry-run) DRY=1 ;;
      -h | --help) say "Usage : brain project exempt [-C dir] (\"raison\" | --remove)"; return 0 ;;
      *) _pe_reason=${_pe_reason:+$_pe_reason }$1 ;;
    esac
    shift
  done
  PD=$(proj_dir "$_pe_dir")
  _pe_f="$PD/.agent-brain/exempt"
  if [ "$_pe_rm" = 1 ]; then
    if [ ! -f "$_pe_f" ]; then skip "Aucune exemption à retirer ($(tilde "$_pe_f"))"; return 0; fi
    if [ "$DRY" = 1 ]; then say "${D}[dry-run] supprimerait $(tilde "$_pe_f")${N}"; return 0; fi
    rm -f "$_pe_f"
    rmdir "$PD/.agent-brain" 2>/dev/null || true
    ok "Exemption retirée : $(tilde "$_pe_f")"; return 0
  fi
  [ -n "$_pe_reason" ] || die "raison requise : brain project exempt \"raison\""
  if [ "$DRY" = 1 ]; then say "${D}[dry-run] écrirait $(tilde "$_pe_f") : $_pe_reason${N}"; return 0; fi
  mkdir -p "$PD/.agent-brain"
  printf '# Exempté le %s\n%s\n' "$(date '+%Y-%m-%d %H:%M')" "$_pe_reason" >"$_pe_f"
  ok "Projet exempté : $(tilde "$_pe_f")"
}

# proj_skip_clear FILE [HOOK] : supprime toutes les dérogations ou celles du hook donné.
proj_skip_clear() {
  _psc_f=$1 _psc_h=${2:-}
  if [ ! -f "$_psc_f" ]; then skip "Aucune dérogation active ($(tilde "$_psc_f"))"; return 0; fi
  if [ "$DRY" = 1 ]; then say "${D}[dry-run] nettoierait $(tilde "$_psc_f")${N}"; return 0; fi
  if [ -z "$_psc_h" ]; then
    rm -f "$_psc_f"
  else
    _psc_tmp="$_psc_f.tmp.$$"
    grep -Ev "^[[:space:]]*$_psc_h([[:space:]:#-]|$)" "$_psc_f" >"$_psc_tmp" || true
    if [ -s "$_psc_tmp" ]; then mv -f "$_psc_tmp" "$_psc_f"; else rm -f "$_psc_tmp" "$_psc_f"; fi
  fi
  rmdir "$(dirname "$_psc_f")" 2>/dev/null || true
  ok "Dérogation(s) retirée(s) : $(tilde "$_psc_f")"
}

# proj_skip [OPTIONS] <hook> "raison" : gère .agent-brain/skip.
proj_skip() {
  _ps_mode=add _ps_dir="" _ps_hook="" _ps_reason=""
  while [ $# -gt 0 ]; do
    case "$1" in
      --list) _ps_mode=list ;;
      --clear) _ps_mode=clear ;;
      -C | --dir) [ $# -ge 2 ] || die "$1 attend un dossier"; _ps_dir=$2; shift ;;
      --dir=*) _ps_dir=${1#--dir=} ;;
      -n | --dry-run) DRY=1 ;;
      -h | --help) say "Usage : brain project skip [-C dir] (<hook> \"raison\" | --list | --clear [hook])"; return 0 ;;
      *) if [ -z "$_ps_hook" ]; then _ps_hook=${1%.sh}; else _ps_reason=${_ps_reason:+$_ps_reason }$1; fi ;;
    esac
    shift
  done
  PD=$(proj_dir "$_ps_dir"); _ps_f="$PD/.agent-brain/skip"
  [ -z "$_ps_hook" ] || case "$_ps_hook" in *[!A-Za-z0-9._-]*) die "nom de hook invalide : $_ps_hook" ;; esac
  case "$_ps_mode" in
    list) if [ -s "$_ps_f" ]; then cat "$_ps_f"; else skip "Aucune dérogation active ($(tilde "$_ps_f"))"; fi ;;
    clear) proj_skip_clear "$_ps_f" "$_ps_hook" ;;
    add)
      if [ -z "$_ps_hook" ] || [ -z "$_ps_reason" ]; then die "usage : brain project skip <hook> \"raison\""; fi
      [ "$_ps_hook" != self-protect ] || die "self-protect ne peut pas être désactivé"
      if [ "$DRY" = 1 ]; then say "${D}[dry-run] ajouterait $_ps_hook dans $(tilde "$_ps_f")${N}"; return 0; fi
      mkdir -p "$PD/.agent-brain"
      printf '%s : %s  # %s\n' "$_ps_hook" "$_ps_reason" "$(date '+%Y-%m-%d %H:%M')" >>"$_ps_f"
      ok "Dérogation ajoutée pour $_ps_hook dans $(tilde "$_ps_f")" ;;
  esac
}

# cmd_project : point d'entrée de brain project (check | exempt | skip).
cmd_project() {
  _cp_sub="" _cp_dir=""
  while [ $# -gt 0 ]; do
    case "$1" in
      -C | --dir) [ $# -ge 2 ] || die "$1 attend un dossier"; _cp_dir=$2; shift 2 ;;
      --dir=*) _cp_dir=${1#--dir=}; shift ;;
      -n | --dry-run) DRY=1; shift ;;
      -h | --help | help) say "Usage : brain project <check|exempt|skip> [options]"; return 0 ;;
      check | exempt | skip) _cp_sub=$1; shift; break ;;
      *) die "sous-commande inconnue : $1 (check, exempt ou skip)" ;;
    esac
  done
  [ -z "$_cp_dir" ] || set -- "$@" -C "$_cp_dir"
  case "${_cp_sub:-check}" in
    check) proj_check "$@" ;;
    exempt) proj_exempt "$@" ;;
    skip) proj_skip "$@" ;;
  esac
}
