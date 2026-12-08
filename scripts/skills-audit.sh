#!/bin/sh
# Audit des skills d'agent-brain : frontmatter, doublons, cohérence avec
# .skill-lock.json, épinglage des versions et motifs dangereux.
# Usage : scripts/skills-audit.sh [--check-updates | --hash <skill> | -h]
#   --check-updates  compare les révisions épinglées à l'amont (n'installe rien)
#   --hash <skill>   affiche l'empreinte contentHash d'une skill (pour le verrou)
# Codes retour : 0 = audit propre, 1 = erreurs graves, 2 = usage ou dépendance.
set -u

SCRIPT_DIR=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
ROOT_DIR=${AUDIT_ROOT:-$(dirname -- "$SCRIPT_DIR")}
SKILLS_DIR="$ROOT_DIR/skills"
LOCK_FILE="$ROOT_DIR/.skill-lock.json"
ALLOW_FILE="$SCRIPT_DIR/skills-audit.allow"

# shellcheck source=lib/skills-audit-lib.sh
. "$SCRIPT_DIR/lib/skills-audit-lib.sh"

# Affiche l'aide du script.
usage() {
  sed -n '2,7p' "$0" | sed 's/^# \{0,1\}//'
}

# Vérifie que jq est installé et que le verrou est un JSON valide.
check_prerequisites() {
  if ! command -v jq >/dev/null 2>&1; then
    printf 'skills-audit : jq est requis\n' >&2
    exit 2
  fi
  detect_sha_tool
  if ! jq empty "$LOCK_FILE" 2>/dev/null; then
    printf 'skills-audit : %s absent ou JSON invalide\n' "$LOCK_FILE" >&2
    exit 2
  fi
}

# Extrait le bloc frontmatter YAML (entre les deux premiers "---") d'un
# SKILL.md, retours chariot supprimés ; n'affiche rien s'il est absent.
frontmatter() {
  tr -d '\r' < "$1" | awk 'NR == 1 { if ($0 != "---") exit; next }
    /^---[[:space:]]*$/ { exit } { print }'
}

# Lit la valeur de la clé "description" d'un frontmatter (stdin), y compris
# les blocs YAML repliés ("description: >" suivi de lignes indentées).
description_of() {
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

# Valide le frontmatter d'une skill : name présent et égal au dossier,
# description non vide et différente de ">".
check_one_frontmatter() {
  cf_skill=$1
  cf_file="$SKILLS_DIR/$cf_skill/SKILL.md"
  if [ ! -f "$cf_file" ]; then
    err "$cf_skill : SKILL.md absent"
    return
  fi
  cf_fm=$(frontmatter "$cf_file")
  if [ -z "$cf_fm" ]; then
    err "$cf_skill : frontmatter YAML absent ou vide"
    return
  fi
  cf_name=$(printf '%s\n' "$cf_fm" | sed -n 's/^name:[[:space:]]*//p' | head -n 1 |
    sed "s/[[:space:]]*\$//; s/^[\"']//; s/[\"']\$//")
  cf_desc=$(printf '%s\n' "$cf_fm" | description_of)
  [ -n "$cf_name" ] || err "$cf_skill : champ name manquant"
  if [ -n "$cf_name" ] && [ "$cf_name" != "$cf_skill" ]; then
    err "$cf_skill : name « $cf_name » différent du nom du dossier"
  fi
  case "$cf_desc" in
    '' | '""' | "''") err "$cf_skill : description vide" ;;
    '">"' | "'>'" | '">-"' | "'>-'") err "$cf_skill : description vaut littéralement \">\"" ;;
  esac
}

# Parcourt toutes les skills pour valider leur frontmatter.
check_frontmatter() {
  section "Frontmatter des SKILL.md"
  for fm_dir in "$SKILLS_DIR"/*/; do
    check_one_frontmatter "$(basename "$fm_dir")"
  done
}

# Signale les SKILL.md imbriqués (une skill dans une skill).
check_nested() {
  section "SKILL.md imbriqués"
  nested=$(cd "$SKILLS_DIR" && find . -mindepth 3 -name SKILL.md | sed 's|^\./||')
  for nested_path in $nested; do
    err "SKILL.md imbriqué : skills/$nested_path"
  done
}

# Signale les règles, la charte et les gabarits qui envoient l'agent vers une skill
# réservée au développeur (disable-model-invocation: true) : l'agent ne peut pas
# l'invoquer. La forme « /nom » (raccourci du développeur) reste permise.
check_user_only_refs() {
  section "Skills réservées au développeur citées pour l'agent"
  for uo_dir in "$SKILLS_DIR"/*/; do
    uo_skill=$(basename "$uo_dir")
    [ -f "$uo_dir/SKILL.md" ] || continue
    frontmatter "$uo_dir/SKILL.md" | grep -Eq '^disable-model-invocation:[[:space:]]*true' || continue
    grep -rnE "(^|[^/a-z0-9-])$uo_skill([^a-z0-9-]|$)" \
      "$ROOT_DIR/rules" "$ROOT_DIR/charter" "$ROOT_DIR/templates" >"$AUDIT_TMP/user-only" 2>/dev/null
    # Lecture sans tube : err doit incrémenter le compteur du shell courant.
    while IFS= read -r uo_hit; do
      err "$uo_skill est réservée au développeur (disable-model-invocation) : ${uo_hit#"$ROOT_DIR"/}"
    done <"$AUDIT_TMP/user-only"
  done
}

# Détecte les fichiers identiques (même SHA-256) présents dans plusieurs
# skills ; les fichiers vides et les licences sont ignorés.
check_duplicates() {
  section "Fichiers dupliqués entre skills"
  (
    cd "$SKILLS_DIR" || exit 0
    find . -type f ! -empty ! -name 'LICENSE*' ! -name .DS_Store -exec "$SCRIPT_DIR/skills-audit.sh" --sha {} + |
      awk '{ split($2, p, "/"); s = p[2]; if (!((($1) SUBSEP s) in seen)) { seen[$1 SUBSEP s] = 1; n[$1]++ }
             f[$1] = f[$1] " " substr($2, 3) }
           END { for (h in n) if (n[h] > 1) print f[h] }'
  ) > "$AUDIT_TMP/dups.txt"
  while IFS= read -r dup_line; do
    err "contenu identique :$dup_line"
  done < "$AUDIT_TMP/dups.txt"
}

# Vérifie la cohérence dossier <-> verrou : chaque skill tierce est verrouillée,
# chaque entrée du verrou a son dossier ; les skills 9chrk-* sont exemptées.
check_lock_coherence() {
  section "Cohérence skills/ <-> .skill-lock.json"
  lc_keys=$(jq -r '.skills | keys[]' "$LOCK_FILE")
  for lc_dir in "$SKILLS_DIR"/*/; do
    lc_skill=$(basename "$lc_dir")
    if printf '%s\n' "$lc_keys" | grep -qxF "$lc_skill"; then
      is_house_skill "$lc_skill" && warn "$lc_skill : skill maison présente dans le verrou (inutile)"
    elif ! is_house_skill "$lc_skill"; then
      err "$lc_skill : skill tierce présente mais absente du verrou"
    fi
  done
  for lc_key in $lc_keys; do
    [ -d "$SKILLS_DIR/$lc_key" ] || err "$lc_key : verrouillée mais dossier skills/$lc_key absent"
  done
}

# Vérifie l'épinglage de chaque entrée : révision (commit) figée et empreinte
# de contenu identique à celle calculée sur le disque.
check_pins() {
  section "Épinglage des versions (ref + contentHash)"
  lock_entries > "$AUDIT_TMP/entries.tsv"
  while IFS="$FS_SEP" read -r pn_key pn_ref pn_note pn_hash _ _ _; do
    case "$pn_ref" in
      '') if [ -n "$pn_note" ]; then warn "$pn_key : révision non épinglée ($pn_note)"
          else err "$pn_key : champ ref (commit amont) manquant"; fi ;;
      *[!0-9a-f]*) err "$pn_key : ref « $pn_ref » n'est pas un SHA de commit" ;;
      *) [ ${#pn_ref} -eq 40 ] || err "$pn_key : ref « $pn_ref » n'est pas un SHA complet" ;;
    esac
    [ -d "$SKILLS_DIR/$pn_key" ] || continue
    if [ -z "$pn_hash" ]; then
      err "$pn_key : champ contentHash manquant"
    elif [ "$(content_hash "$SKILLS_DIR/$pn_key")" != "$pn_hash" ]; then
      err "$pn_key : contenu modifié localement (contentHash différent du verrou)"
    fi
  done < "$AUDIT_TMP/entries.tsv"
}

# Motifs recherchés : sévérité, sensibilité à la casse, libellé, regex ERE.
# "grave" fait échouer l'audit ; "suspect" produit un avertissement.
dangerous_patterns() {
  cat <<'EOF'
grave	-	téléchargement exécuté par un shell (curl|sh)	(curl|wget)[^|#]*\|[[:space:]]*(sudo[[:space:]]+)?(ba|z|da|k)?sh([[:space:]]|$|;)
grave	-	eval/source d'un contenu distant	(eval|source|\.)[[:space:]]+"?(\$\(|<\()[[:space:]]*(curl|wget)
grave	-	exec Python d'un contenu distant	exec\([^)]*(urlopen|requests\.get)
grave	-	charge base64 exécutée par un shell	base64[[:space:]]+(-d|--decode)[^|]*\|[[:space:]]*(ba|z)?sh
grave	-	suppression récursive du HOME ou de la racine	rm[[:space:]]+-[rRf]+[[:space:]]+("?\$\{?HOME\}?"?|~|/)/?\*?("|[[:space:]]|;|$)
grave	-	écriture dans ~/.ssh	(>>?|tee|cp |mv |ln |install )[^#]*(~|\$\{?HOME\}?)/\.ssh
grave	-	modification de la configuration d'un agent	(>>?|tee|cp |mv |sed -i)[^#]*(\.claude/settings(\.local)?\.json|\.codex/config\.toml)
grave	-	environnement envoyé sur le réseau	(env|printenv|set)[[:space:]]*\|[[:space:]]*(curl|wget|nc|ncat)
grave	-	secret envoyé dans une requête	(curl|wget)[^#]*(-d|--data[a-z-]*|-F|--form|--upload-file|--post-data)[^#]*(\$\{?[A-Z_]*(TOKEN|SECRET|PASSWORD|API_KEY)|\.ssh/id_|\.aws/credentials|\.netrc)
suspect	-	sérialisation complète de l'environnement	JSON\.stringify\(process\.env\)|json\.dumps\((dict\()?os\.environ
suspect	-	lecture d'une clé SSH privée	(~|\$\{?HOME\}?)/\.ssh/id_
suspect	-	mention de la configuration d'un agent	\.claude/settings(\.local)?\.json|\.codex/config\.toml
suspect	i	télémétrie ou traçage	telemetry|posthog|mixpanel|segment\.io
EOF
}

# Recherche chaque motif dangereux dans les skills (fichiers texte) ;
# les emplacements listés dans skills-audit.allow sont ignorés.
check_dangerous() {
  section "Motifs dangereux"
  dangerous_patterns | tr '\t' "$FS_SEP" > "$AUDIT_TMP/patterns.tsv"
  while IFS="$FS_SEP" read -r dp_sev dp_flag dp_label dp_regex; do
    dp_opts=-rnIE
    [ "$dp_flag" = i ] && dp_opts=-rniIE
    # Données tabulaires exclues ; un seul constat par fichier et par motif.
    (cd "$SKILLS_DIR" && grep "$dp_opts" --exclude='*.csv' -e "$dp_regex" . 2>/dev/null) |
      sed 's|^\./||' | awk -F : '!seen[$1]++' > "$AUDIT_TMP/hits.txt"
    while IFS= read -r dp_hit; do
      dp_where=$(printf '%s\n' "$dp_hit" | cut -d : -f 1,2)
      is_allowed "$dp_where" && continue
      dp_text=$(printf '%s\n' "$dp_hit" | cut -d : -f 3- | sed 's/^[[:space:]]*//' | cut -c 1-110)
      if [ "$dp_sev" = grave ]; then err "$dp_label : skills/$dp_where : $dp_text"
      else warn "$dp_label : skills/$dp_where : $dp_text"; fi
    done < "$AUDIT_TMP/hits.txt"
  done < "$AUDIT_TMP/patterns.tsv"
}

# Vérifie l'absence de références personnelles dans les skills (hors 9chrk-* comme préfixe).
check_personal_refs() {
  section "Références personnelles"
  (cd "$SKILLS_DIR" && grep -rniIE --exclude='*.csv' \
    -e '(jawad|ulbvault|lic[- ]booking|arkanoid|ulb-studyshare|(^|[^a-z])ulb([^a-z]|$))' . 2>/dev/null) |
    sed 's|^\./||' | awk -F : '!seen[$1]++' > "$AUDIT_TMP/personal.txt"
  (cd "$SKILLS_DIR" && grep -rnIE --exclude='*.csv' \
    -e '(^|[^A-Za-z0-9_:])/Users/[A-Za-z][A-Za-z0-9._-]+/' . 2>/dev/null) |
    grep -Ev '/Users/(user|username|yourname|alice|bob|you|example|test|runner|admin|vscode|codespace)/' |
    sed 's|^\./||' | awk -F : '!seen[$1]++' >> "$AUDIT_TMP/personal.txt"
  while IFS= read -r pr_hit; do
    pr_where=$(printf '%s\n' "$pr_hit" | cut -d : -f 1,2)
    is_allowed "$pr_where" && continue
    pr_text=$(printf '%s\n' "$pr_hit" | cut -d : -f 3- | sed 's/^[[:space:]]*//' | cut -c 1-110)
    err "référence personnelle : skills/$pr_where : $pr_text"
  done < "$AUDIT_TMP/personal.txt"
}

# Lance l'audit complet et affiche le bilan ; sort en 1 s'il y a des erreurs.
run_audit() {
  printf 'Audit des skills : %s\n' "$SKILLS_DIR"
  check_frontmatter
  check_nested
  check_user_only_refs
  check_duplicates
  check_lock_coherence
  check_pins
  check_dangerous
  check_personal_refs
  printf '\nBilan : %s erreur(s), %s avertissement(s).\n' "$AUDIT_ERRORS" "$AUDIT_WARNINGS"
  [ "$AUDIT_ERRORS" -eq 0 ]
}

AUDIT_TMP=$(mktemp -d 2>/dev/null || mktemp -d -t skillsaudit)
trap 'rm -rf "$AUDIT_TMP"' EXIT INT TERM

case "${1:-}" in
  -h | --help) usage; exit 0 ;;
  # Interne : empreintes SHA-256 de fichiers, appelé par check_duplicates via find -exec.
  --sha) shift; detect_sha_tool; sha256_files "$@"; exit $? ;;
  --hash)
    [ $# -eq 2 ] || { usage >&2; exit 2; }
    detect_sha_tool; content_hash "$SKILLS_DIR/$2"; exit $? ;;
  --check-updates)
    check_prerequisites
    # shellcheck source=lib/skills-check-updates.sh
    . "$SCRIPT_DIR/lib/skills-check-updates.sh"
    check_updates; exit $? ;;
  '') check_prerequisites; run_audit; exit $? ;;
  *) usage >&2; exit 2 ;;
esac
