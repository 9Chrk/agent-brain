# shellcheck shell=sh
# Mode --check-updates de scripts/skills-audit.sh : compare la révision
# épinglée de chaque skill tierce à la branche par défaut de son dépôt amont
# et affiche les mises à jour disponibles avec un résumé des changements.
# N'installe et ne modifie jamais rien : la décision reste humaine.
# Ce fichier est sourcé par skills-audit.sh (qui fournit AUDIT_TMP, warn, etc.).

UPDATES_FOUND=0

# Clone (sans blobs ni checkout) un dépôt amont dans le cache temporaire, une
# seule fois par URL, et affiche le chemin du clone ; code 1 en cas d'échec.
upstream_clone() {
  uc_url=$1
  uc_dir="$AUDIT_TMP/upstream/$(printf '%s' "$uc_url" | tr -c 'A-Za-z0-9' '_')"
  if [ ! -d "$uc_dir" ]; then
    mkdir -p "$AUDIT_TMP/upstream"
    GIT_TERMINAL_PROMPT=0 git clone --quiet --filter=blob:none --no-checkout \
      "$uc_url" "$uc_dir" >/dev/null 2>&1 || { rm -rf "$uc_dir"; return 1; }
  fi
  printf '%s\n' "$uc_dir"
}

# Affiche le résumé des changements amont d'une skill entre la version
# épinglée et la tête : commits (si la ref est connue) et fichiers touchés.
print_change_summary() {
  cs_repo=$1 cs_ref=$2 cs_dir=$3 cs_tree=$4
  if [ -n "$cs_ref" ] && git -C "$cs_repo" cat-file -e "$cs_ref^{commit}" 2>/dev/null; then
    printf '      Commits depuis %s :\n' "$(printf '%s' "$cs_ref" | cut -c 1-12)"
    git -C "$cs_repo" log --oneline --no-merges "$cs_ref..HEAD" -- "$cs_dir" |
      head -n 10 | sed 's/^/        /'
  fi
  printf '      Fichiers modifiés :\n'
  git -C "$cs_repo" diff --stat "$cs_tree" "HEAD:$cs_dir" 2>/dev/null |
    tail -n 15 | sed 's/^/        /'
}

# Vérifie une entrée du verrou : affiche « à jour », la mise à jour disponible
# avec son résumé, ou un avertissement si l'amont est inaccessible.
check_one_update() {
  cu_key=$1 cu_ref=$2 cu_url=$3 cu_path=$4 cu_tree=$5
  if [ -z "$cu_url" ]; then
    warn "$cu_key : pas de sourceUrl, vérification impossible"
    return
  fi
  if ! cu_repo=$(upstream_clone "$cu_url"); then
    warn "$cu_key : dépôt amont inaccessible ($cu_url)"
    return
  fi
  cu_dir=$(dirname "$cu_path")
  if ! cu_head_tree=$(git -C "$cu_repo" rev-parse --verify --quiet "HEAD:$cu_dir"); then
    warn "$cu_key : dossier $cu_dir absent de la branche par défaut amont"
    return
  fi
  if [ "$cu_head_tree" = "$cu_tree" ]; then
    printf '  [À JOUR] %s\n' "$cu_key"
    return
  fi
  UPDATES_FOUND=$((UPDATES_FOUND + 1))
  cu_head=$(git -C "$cu_repo" rev-list -1 HEAD -- "$cu_dir")
  printf '  [MAJ]    %s : %s -> %s\n' "$cu_key" \
    "$(printf '%s' "${cu_ref:-inconnue}" | cut -c 1-12)" "$(printf '%s' "$cu_head" | cut -c 1-12)"
  print_change_summary "$cu_repo" "$cu_ref" "$cu_dir" "$cu_tree"
}

# Point d'entrée du mode --check-updates : parcourt tout le verrou puis
# rappelle que rien n'a été installé. Retourne toujours 0 (informatif).
check_updates() {
  if ! command -v git >/dev/null 2>&1; then
    printf 'skills-audit : git est requis pour --check-updates\n' >&2
    return 2
  fi
  section "Mises à jour disponibles (rien n'est installé)"
  lock_entries > "$AUDIT_TMP/entries.tsv"
  while IFS="$FS_SEP" read -r ck_key ck_ref _ _ ck_url ck_path ck_tree; do
    check_one_update "$ck_key" "$ck_ref" "$ck_url" "$ck_path" "$ck_tree"
  done < "$AUDIT_TMP/entries.tsv"
  printf '\nBilan : %s mise(s) à jour disponible(s), %s avertissement(s).\n' \
    "$UPDATES_FOUND" "$AUDIT_WARNINGS"
  if [ "$UPDATES_FOUND" -gt 0 ]; then
    printf 'Aucune installation effectuée. Pour appliquer une mise à jour : la relire,\n'
    printf 'remplacer le dossier, puis mettre à jour ref, skillFolderHash et contentHash\n'
    printf '(scripts/skills-audit.sh --hash <skill>) dans .skill-lock.json.\n'
  fi
  return 0
}
