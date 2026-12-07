# shellcheck shell=sh disable=SC2034,SC2119,SC2120
# Commande brain skills : inventaire, intégrité SHA-256 (.skill-lock.json), audit et dérive.
# Module de brain : sourcé par le script brain, pas exécuté seul.

# sk_house_prefixes : lit les préfixes de skills maison depuis brain.conf (au moins 9chrk-).
sk_house_prefixes() {
  _shp=$(read_conf_val "$BRAIN_CONF" HOUSE_SKILL_PREFIXES "9chrk-")
  printf '%s' "${_shp:-9chrk-}"
}

# sk_is_house SKILL : vrai si la skill porte un préfixe maison.
sk_is_house() {
  for _sih_p in $(sk_house_prefixes); do
    case "$1" in "${_sih_p}"*) return 0 ;; esac
  done
  return 1
}

# sk_sha_tool : choisit l'outil SHA-256 disponible (sha256sum, shasum ou openssl).
sk_sha_tool() {
  if have sha256sum; then echo sha256sum
  elif have shasum; then echo shasum
  elif have openssl; then echo openssl
  else return 1; fi
}

# sk_sha_file TOOL FILE : affiche l'empreinte hexadécimale SHA-256 d'un fichier.
sk_sha_file() {
  case "$1" in
    sha256sum) sha256sum "$2" | cut -d ' ' -f 1 ;;
    shasum) shasum -a 256 "$2" | cut -d ' ' -f 1 ;;
    openssl) openssl dgst -sha256 -r "$2" | cut -d ' ' -f 1 ;;
  esac
}

# sk_sha_stdin TOOL : affiche l'empreinte hexadécimale SHA-256 lue sur stdin.
sk_sha_stdin() {
  case "$1" in
    sha256sum) sha256sum | cut -d ' ' -f 1 ;;
    shasum) shasum -a 256 | cut -d ' ' -f 1 ;;
    openssl) openssl dgst -sha256 -r | cut -d ' ' -f 1 ;;
  esac
}

# sk_content_hash TOOL DIR : calcule « sha256:<hex> » identique à scripts/lib/skills-audit-lib.sh.
sk_content_hash() {
  _sch_tool=$1 _sch_dir=$2
  _sch_sum=$(
    cd "$_sch_dir" || exit 1
    find . -type f ! -name .DS_Store ! -name Thumbs.db | LC_ALL=C sort |
      while IFS= read -r _sch_f; do
        printf '%s  %s\n' "$(sk_sha_file "$_sch_tool" "$_sch_f")" "${_sch_f#./}"
      done | sk_sha_stdin "$_sch_tool"
  ) || return 1
  printf 'sha256:%s\n' "$_sch_sum"
}

# sk_frontmatter FILE : extrait le frontmatter YAML (entre les deux premiers ---).
sk_frontmatter() {
  tr -d '\r' <"$1" | awk 'NR == 1 { if ($0 != "---") exit; next }
    /^---[[:space:]]*$/ { exit } { print }'
}

# sk_desc_value : extrait la clé description du frontmatter lu sur stdin.
sk_desc_value() {
  awk '
    folded && /^[[:space:]]+[^[:space:]]/ { sub(/^[[:space:]]+/, ""); out = out " " $0; next }
    folded { exit }
    /^description:/ {
      v = $0; sub(/^description:[[:space:]]*/, "", v); sub(/[[:space:]]+$/, "", v)
      if (v ~ /^[>|][-+]?$/) { folded = 1; next }
      out = v; exit
    }
    END { sub(/^ /, "", out); print out }'
}

# sk_check_frontmatter SKILL : vérifie SKILL.md, name et description ; retourne 1 si invalide.
sk_check_frontmatter() {
  _scf_s=$1 _scf_f="$AGENTS_HOME/skills/$1/SKILL.md"
  [ -f "$_scf_f" ] || { printf '%s : SKILL.md absent\n' "$_scf_s"; return 1; }
  _scf_fm=$(sk_frontmatter "$_scf_f")
  [ -n "$_scf_fm" ] || { printf '%s : frontmatter YAML absent ou vide\n' "$_scf_s"; return 1; }
  _scf_n=$(printf '%s\n' "$_scf_fm" | sed -n 's/^name:[[:space:]]*//p' | head -n 1 |
    sed "s/[[:space:]]*\$//; s/^[\"']//; s/[\"']\$//")
  _scf_d=$(printf '%s\n' "$_scf_fm" | sk_desc_value)
  [ -n "$_scf_n" ] || { printf '%s : champ name manquant\n' "$_scf_s"; return 1; }
  [ "$_scf_n" = "$_scf_s" ] || { printf '%s : name « %s » différent du dossier\n' "$_scf_s" "$_scf_n"; return 1; }
  case "$_scf_d" in
    '' | '""' | "''" | '">"' | "'>'" | '">-"' | "'>-'")
      printf '%s : description vide ou invalide\n' "$_scf_s"; return 1 ;;
  esac
  return 0
}

# sk_lock_keys LOCK_FILE : affiche une clé verrouillée par ligne.
sk_lock_keys() {
  if [ -f "$1" ] && have jq; then
    jq -r '.skills // {} | keys[]' "$1" 2>/dev/null || true
  fi
}

# sk_lock_field LOCK_FILE SKILL FIELD : lit un champ du verrou pour une skill.
sk_lock_field() {
  if [ -f "$1" ] && have jq; then
    jq -r --arg s "$2" --arg f "$3" '.skills[$s][$f] // empty' "$1" 2>/dev/null || true
  fi
}

# sk_orphans LOCK_FILE : liste les clés de .skill-lock.json absentes de skills/.
sk_orphans() {
  for _so_k in $(sk_lock_keys "$1"); do
    [ -d "$AGENTS_HOME/skills/$_so_k" ] || printf '%s\n' "$_so_k"
  done
}

# sk_status : inventaire des skills par pack (origine, statut dans le profil, verrou).
sk_status() {
  if load_profile; then normalize >/dev/null; else defaults; normalize >/dev/null; fi
  _sk_act=" $(selected_skills | tr '\n' ' ') "
  _sk_lock="$AGENTS_HOME/.skill-lock.json"
  _sk_tot=0 _sk_on=0 _sk_house=0 _sk_third=0
  title "Inventaire des skills (profil SKILLS=$SKILLS)"
  _sk_lines=$(pack_lines)
  _sk_old_ifs=$IFS; IFS='
'
  for _sk_line in $_sk_lines; do
    IFS='|' read -r _sk_pid _sk_plb _sk_psk <<EOF
$_sk_line
EOF
    printf '\n%s%s%s %s(%s)%s\n' "$B" "$_sk_pid" "$N" "$D" "$_sk_plb" "$N"
    IFS=' '
    for _sk_s in $_sk_psk; do
      _sk_tot=$((_sk_tot + 1))
      case "$_sk_act" in *" $_sk_s "*) _sk_mark="${G}x${N}"; _sk_on=$((_sk_on + 1)) ;; *) _sk_mark=" " ;; esac
      if sk_is_house "$_sk_s"; then
        _sk_orig="maison" _sk_pin="-" _sk_house=$((_sk_house + 1))
      else
        _sk_orig="tierce" _sk_third=$((_sk_third + 1))
        if ! have jq || [ ! -f "$_sk_lock" ]; then _sk_pin="verrou non lu"
        elif ! sk_lock_keys "$_sk_lock" | grep -qxF "$_sk_s"; then _sk_pin="absente du verrou"
        else
          _sk_ref=$(sk_lock_field "$_sk_lock" "$_sk_s" ref)
          if [ -n "$_sk_ref" ]; then _sk_pin=$(printf '%s' "$_sk_ref" | cut -c1-7); else _sk_pin="non épinglée"; fi
        fi
      fi
      printf '  [%s] %-32s %-6s  %s%s%s\n' "$_sk_mark" "$_sk_s" "$_sk_orig" "$D" "$_sk_pin" "$N"
    done
  done
  IFS=$_sk_old_ifs
  _sk_orph=$(sk_orphans "$_sk_lock" | tr '\n' ' ' | sed 's/ $//')
  [ -z "$_sk_orph" ] || printf '\n%s⚠ Entrées orphelines dans .skill-lock.json :%s %s\n' "$Y" "$N" "$_sk_orph"
  _sk_unp=$(unpacked_skills | wc -l | tr -d ' ')
  _sk_oc=0; [ -z "$_sk_orph" ] || _sk_oc=$(printf '%s' "$_sk_orph" | wc -w | tr -d ' ')
  say ""; say "Bilan : $_sk_tot skill(s) ($_sk_on active(s), $_sk_house maison, $_sk_third tierce(s), $_sk_unp non classée(s), $_sk_oc orpheline(s))."
}

# sk_verify : vérifie frontmatter, cohérence verrou et SHA-256 contentHash des skills tierces.
sk_verify() {
  have jq || die "jq est requis pour brain skills verify"
  _sv_tool=$(sk_sha_tool) || die "aucun outil SHA-256 disponible (sha256sum, shasum, openssl)"
  _sv_lock="$AGENTS_HOME/.skill-lock.json"
  jq empty "$_sv_lock" 2>/dev/null || die "$(tilde "$_sv_lock") absent ou JSON invalide"
  title "Vérification des skills"
  _sv_err=0 _sv_warn=0 _sv_keys=$(sk_lock_keys "$_sv_lock")
  for _sv_d in "$AGENTS_HOME"/skills/*/; do
    [ -d "$_sv_d" ] || continue
    _sv_s=$(basename "$_sv_d")
    if ! _sv_msg=$(sk_check_frontmatter "$_sv_s"); then
      printf '  %s✗%s %s\n' "$R" "$N" "$_sv_msg" >&2; _sv_err=$((_sv_err + 1))
    fi
    if sk_is_house "$_sv_s"; then
      if printf '%s\n' "$_sv_keys" | grep -qxF "$_sv_s"; then
        warn "$_sv_s : skill maison présente dans le verrou (inutile)"; _sv_warn=$((_sv_warn + 1))
      fi
      continue
    fi
    if ! printf '%s\n' "$_sv_keys" | grep -qxF "$_sv_s"; then
      printf '  %s✗%s %s : skill tierce absente de .skill-lock.json\n' "$R" "$N" "$_sv_s" >&2; _sv_err=$((_sv_err + 1)); continue
    fi
    _sv_ref=$(sk_lock_field "$_sv_lock" "$_sv_s" ref) _sv_note=$(sk_lock_field "$_sv_lock" "$_sv_s" refNote)
    _sv_hash=$(sk_lock_field "$_sv_lock" "$_sv_s" contentHash)
    if [ -z "$_sv_ref" ]; then
      if [ -n "$_sv_note" ]; then warn "$_sv_s : révision non épinglée ($_sv_note)"; _sv_warn=$((_sv_warn + 1))
      else printf '  %s✗%s %s : champ ref manquant dans le verrou\n' "$R" "$N" "$_sv_s" >&2; _sv_err=$((_sv_err + 1)); fi
    fi
    if [ -z "$_sv_hash" ]; then
      printf '  %s✗%s %s : champ contentHash manquant\n' "$R" "$N" "$_sv_s" >&2; _sv_err=$((_sv_err + 1))
    elif [ "$(sk_content_hash "$_sv_tool" "$_sv_d")" != "$_sv_hash" ]; then
      printf '  %s✗%s %s : contenu modifié localement (empreinte SHA-256 différente du verrou)\n' "$R" "$N" "$_sv_s" >&2; _sv_err=$((_sv_err + 1))
    fi
  done
  for _sv_k in $(sk_orphans "$_sv_lock"); do
    printf '  %s✗%s %s : verrouillée dans .skill-lock.json mais dossier skills/%s absent (orpheline)\n' "$R" "$N" "$_sv_k" "$_sv_k" >&2
    _sv_err=$((_sv_err + 1))
  done
  for _sv_u in $(unpacked_skills); do warn "$_sv_u : non classée dans modules/skill-packs.txt"; _sv_warn=$((_sv_warn + 1)); done
  say ""; say "Bilan : $_sv_err erreur(s), $_sv_warn avertissement(s)."
  [ "$_sv_err" -eq 0 ]
}

# sk_diff : signale dérives locales SHA-256, skills non classées/inactives et orphelines.
sk_diff() {
  if load_profile; then normalize >/dev/null; else defaults; normalize >/dev/null; fi
  _sd_lock="$AGENTS_HOME/.skill-lock.json" _sd_tool=$(sk_sha_tool || true) _sd_any=0
  title "Écarts et nouveautés des skills"
  _sd_unp=$(unpacked_skills | tr '\n' ' ' | sed 's/ $//')
  [ -z "$_sd_unp" ] || { say "  Non classées (hors modules/skill-packs.txt) : $_sd_unp"; _sd_any=1; }
  _sd_act=" $(selected_skills | tr '\n' ' ') " _sd_inact=""
  for _sd_s in $(all_skills); do
    case "$_sd_act" in *" $_sd_s "*) ;; *) _sd_inact="${_sd_inact:+$_sd_inact }$_sd_s" ;; esac
  done
  [ -z "$_sd_inact" ] || { say "  Disponibles mais inactives dans le profil : $_sd_inact"; _sd_any=1; }
  if have jq && [ -f "$_sd_lock" ]; then
    _sd_keys=$(sk_lock_keys "$_sd_lock")
    for _sd_d in "$AGENTS_HOME"/skills/*/; do
      [ -d "$_sd_d" ] || continue
      _sd_s=$(basename "$_sd_d"); sk_is_house "$_sd_s" && continue
      if ! printf '%s\n' "$_sd_keys" | grep -qxF "$_sd_s"; then
        say "  Skill tierce absente du verrou : $_sd_s"; _sd_any=1
      elif [ -n "$_sd_tool" ]; then
        _sd_h=$(sk_lock_field "$_sd_lock" "$_sd_s" contentHash)
        [ -z "$_sd_h" ] || [ "$(sk_content_hash "$_sd_tool" "$_sd_d")" = "$_sd_h" ] || {
          say "  Dérive SHA-256 locale : $_sd_s"; _sd_any=1; }
      fi
    done
    _sd_orph=$(sk_orphans "$_sd_lock" | tr '\n' ' ' | sed 's/ $//')
    [ -z "$_sd_orph" ] || { say "  Entrées orphelines dans .skill-lock.json : $_sd_orph"; _sd_any=1; }
  fi
  [ "$_sd_any" = 1 ] || ok "Aucun écart détecté."
}

# cmd_skills [status|verify|audit|diff] : point d'entrée de brain skills.
cmd_skills() {
  case "${1:-status}" in
    status) sk_status ;;
    verify) sk_verify ;;
    audit)
      [ -f "$AGENTS_HOME/scripts/skills-audit.sh" ] || die "script absent : $(tilde "$AGENTS_HOME/scripts/skills-audit.sh")"
      AUDIT_ROOT="$AGENTS_HOME" sh "$AGENTS_HOME/scripts/skills-audit.sh"
      ;;
    diff) sk_diff ;;
    help | -h | --help) say "Usage : brain skills [status | verify | audit | diff]" ;;
    *) die "sous-commande inconnue : $1 (status, verify, audit ou diff)" ;;
  esac
}
