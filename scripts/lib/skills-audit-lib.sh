# shellcheck shell=sh
# Fonctions partagées par scripts/skills-audit.sh : affichage, compteurs,
# empreintes SHA-256 portables (Linux, macOS, Git Bash) et lecture du verrou.
# Ce fichier est sourcé, il ne s'exécute pas seul.

AUDIT_ERRORS=0
AUDIT_WARNINGS=0
# Séparateur de champs non blanc (US, 0x1F) : préserve les champs vides à la lecture.
FS_SEP=$(printf '\037')

# Affiche une erreur bloquante et incrémente le compteur d'erreurs.
err() {
  AUDIT_ERRORS=$((AUDIT_ERRORS + 1))
  printf '  [ERREUR] %s\n' "$*"
}

# Affiche un avertissement non bloquant et incrémente le compteur associé.
warn() {
  AUDIT_WARNINGS=$((AUDIT_WARNINGS + 1))
  printf '  [AVERT.] %s\n' "$*"
}

# Affiche le titre d'une section du rapport.
section() {
  printf '\n== %s\n' "$*"
}

# Choisit l'outil SHA-256 disponible (sha256sum, shasum ou openssl) et le
# mémorise dans SHA_TOOL ; quitte avec le code 2 si aucun n'existe.
detect_sha_tool() {
  if command -v sha256sum >/dev/null 2>&1; then
    SHA_TOOL=sha256sum
  elif command -v shasum >/dev/null 2>&1; then
    SHA_TOOL=shasum
  elif command -v openssl >/dev/null 2>&1; then
    SHA_TOOL=openssl
  else
    printf 'skills-audit : aucun outil SHA-256 (sha256sum, shasum, openssl)\n' >&2
    exit 2
  fi
}

# Calcule l'empreinte SHA-256 de un ou plusieurs fichiers.
# Sortie normalisée, une ligne par fichier : "<hash>  <chemin>".
sha256_files() {
  case "$SHA_TOOL" in
    sha256sum) sha256sum "$@" ;;
    shasum) shasum -a 256 "$@" ;;
    openssl) openssl dgst -sha256 -r "$@" | sed 's/ \*/  /' ;;
  esac
}

# Calcule l'empreinte SHA-256 de l'entrée standard et n'affiche que le hash.
sha256_stdin() {
  case "$SHA_TOOL" in
    sha256sum) sha256sum | cut -d ' ' -f 1 ;;
    shasum) shasum -a 256 | cut -d ' ' -f 1 ;;
    openssl) openssl dgst -sha256 -r | cut -d ' ' -f 1 ;;
  esac
}

# Empreinte de contenu d'un dossier de skill, indépendante de git et de l'OS :
# SHA-256 de la liste triée "<sha256>  <chemin relatif>" de tous ses fichiers
# (hors .DS_Store et Thumbs.db). Affiche "sha256:<hex>".
content_hash() {
  ch_dir=$1
  ch_sum=$(
    cd "$ch_dir" || exit 1
    find . -type f ! -name .DS_Store ! -name Thumbs.db | LC_ALL=C sort |
      while IFS= read -r ch_file; do
        ch_line=$(sha256_files "$ch_file" | cut -d ' ' -f 1)
        printf '%s  %s\n' "$ch_line" "${ch_file#./}"
      done | sha256_stdin
  ) || return 1
  printf 'sha256:%s\n' "$ch_sum"
}

# Liste les entrées du verrou, champs séparés par FS_SEP :
# nom, ref, refNote, contentHash, sourceUrl, skillPath, skillFolderHash.
lock_entries() {
  jq -r '.skills | to_entries[] | [
      .key, (.value.ref // ""), (.value.refNote // ""),
      (.value.contentHash // ""), (.value.sourceUrl // ""),
      (.value.skillPath // ""), (.value.skillFolderHash // "")
    ] | join("\u001f")' "$LOCK_FILE"
}

# Lit les préfixes de skills maison depuis brain.conf (toujours au moins 9chrk-).
house_skill_prefixes() {
  _hsp=""
  _bc="$(dirname "$LOCK_FILE")/brain.conf"
  if [ -f "$_bc" ]; then
    _hsp=$(grep -E '^[[:space:]]*HOUSE_SKILL_PREFIXES[[:space:]]*=' "$_bc" 2>/dev/null | tail -n 1 |
      sed -e 's/^[^=]*=//' -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//' -e 's/^"\(.*\)"$/\1/' -e "s/^'\(.*\)'$/\1/")
  fi
  printf '%s' "${_hsp:-9chrk-}"
}

# Indique (code retour) si une skill est maison, donc exemptée du verrou.
is_house_skill() {
  for _ihs_p in $(house_skill_prefixes); do
    case "$1" in
      "${_ihs_p}"*) return 0 ;;
    esac
  done
  return 1
}

# Indique (code retour) si un emplacement "skill/chemin:ligne" figure dans la
# liste blanche des constats déjà examinés (scripts/skills-audit.allow).
is_allowed() {
  [ -f "$ALLOW_FILE" ] || return 1
  grep -v '^[[:space:]]*#' "$ALLOW_FILE" | cut -d ' ' -f 1 | grep -qxF "$1"
}
