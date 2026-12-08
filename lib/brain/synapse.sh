# shellcheck shell=sh disable=SC2034,SC2119,SC2120
# Gestion du binaire Synapse (`sy`) : détection d'app desktop et téléchargement release vérifié.
# Module de brain : sourcé par le script brain avant update.sh, pas exécuté seul.

# sy_destination : binaire sy à remplacer en compilation source (PATH hors .app, sinon ~/.local/bin/sy).
sy_destination() {
  _sd=$(command -v sy 2>/dev/null || true)
  case "$_sd" in "" | *.app/*) _sd="$HOME/.local/bin/sy" ;; esac
  printf '%s' "$_sd"
}

# sy_install_dest : destination d'installation du binaire précompilé sy.
sy_install_dest() {
  printf '%s' "$HOME/.local/bin/sy"
}

# sy_managed_by_app : vrai (0) si un bundle desktop Synapse.app fournit déjà sy (mis à jour par l'app).
sy_managed_by_app() {
  for _sma_c in \
    "${SYNAPSE_APP_DIR:+$SYNAPSE_APP_DIR/Contents/MacOS/sy}" \
    "/Applications/Synapse.app/Contents/MacOS/sy" \
    "$HOME/Applications/Synapse.app/Contents/MacOS/sy"; do
    [ -n "$_sma_c" ] && [ -x "$_sma_c" ] && [ ! -d "$_sma_c" ] && { printf '%s' "$_sma_c"; return 0; }
  done
  for _sma_c in "$(readlink "$HOME/.local/bin/sy" 2>/dev/null || true)" "$(command -v sy 2>/dev/null || true)"; do
    case "$_sma_c" in
      *Synapse.app/* | *.app/Contents/MacOS/sy)
        printf '%s' "$_sma_c"
        return 0
        ;;
    esac
  done
  return 1
}

# sy_release_asset : nom de l'archive release pour la plateforme courante (SYNAPSE_PLATFORM pour tests).
sy_release_asset() {
  _sra_plat="${SYNAPSE_PLATFORM:-$(uname -s 2>/dev/null || echo unknown):$(uname -m 2>/dev/null || echo unknown)}"
  case "$_sra_plat" in
    Darwin:*) printf '%s' "sy-macos-universal.tar.gz" ;;
    Linux:x86_64 | Linux:amd64) printf '%s' "sy-linux-x86_64.tar.gz" ;;
    *) return 1 ;;
  esac
}

# sy_sha256 FICHIER : calcule l'empreinte SHA-256 hexadécimale en minuscules.
sy_sha256() {
  if have sha256sum; then
    sha256sum "$1" | awk '{print tolower($1)}'
  elif have shasum; then
    shasum -a 256 "$1" | awk '{print tolower($1)}'
  elif have openssl; then
    openssl dgst -sha256 "$1" | awk '{print tolower($NF)}'
  else
    return 1
  fi
}

# sy_download URL DEST : télécharge URL (file:// par copie, sinon curl ou wget) vers DEST.
sy_download() {
  case "$1" in
    file://*)
      [ -r "${1#file://}" ] || return 1
      cp "${1#file://}" "$2"
      ;;
    http://* | https://*)
      if have curl; then
        curl -fsSL --connect-timeout 10 --max-time 60 -o "$2" "$1"
      elif have wget; then
        wget -q -T 60 -O "$2" "$1"
      else
        return 1
      fi
      ;;
    *)
      return 1
      ;;
  esac
}

# sy_parse_checksum ARCHIVE FICHIER_SOMMES : extrait et valide l'empreinte SHA-256 (64 hex).
sy_parse_checksum() {
  _spc_h=$(awk -v f="$1" '
    NF >= 2 {
      name = $2
      sub(/\r$/, "", name)
      sub(/^\*/, "", name)
      sub(/^\.\//, "", name)
      sub(/^.*\//, "", name)
      if (name == f) { print tolower($1); exit }
    }
  ' "$2")
  case "${#_spc_h}:$_spc_h" in
    64:[0-9a-f]*)
      case "$_spc_h" in *[!0-9a-f]*) return 1 ;; esac
      printf '%s' "$_spc_h"
      ;;
    *) return 1 ;;
  esac
}

# sy_abort_or_log MODE MSG_DIRECT MSG_UPDATE [note|log] : échoue en mode direct, journalise en mode update.
sy_abort_or_log() {
  if [ "$1" = direct ]; then
    die "$2"
  elif [ "${4:-log}" = note ]; then
    up_note "$3"
  else
    up_log "$3"
  fi
  return 1
}

# sy_extract_and_install TMP ARCHIVE DEST WANT_SHA MODE : vérifie SHA-256, extrait sy et installe atomiquement.
sy_extract_and_install() {
  _sei_tmp=$1 _sei_arc=$2 _sei_dest=$3 _sei_want=$4 _sei_mode=$5
  _sei_got=$(sy_sha256 "$_sei_tmp/$_sei_arc") || {
    rm -rf "$_sei_tmp"
    sy_abort_or_log "$_sei_mode" "aucun outil SHA-256 trouvé (sha256sum, shasum ou openssl)" \
      "Synapse : impossible de calculer SHA-256 (outil absent)" note || return 0
  }
  [ "$_sei_got" = "$_sei_want" ] || {
    rm -rf "$_sei_tmp"
    sy_abort_or_log "$_sei_mode" "empreinte SHA-256 invalide pour $_sei_arc (attendu $_sei_want, reçu $_sei_got)" \
      "Synapse : empreinte SHA-256 invalide pour $_sei_arc — mise à jour refusée" note || return 0
  }
  mkdir -p "$_sei_tmp/extract"
  tar -xzf "$_sei_tmp/$_sei_arc" -C "$_sei_tmp/extract" >/dev/null 2>&1 || {
    rm -rf "$_sei_tmp"
    sy_abort_or_log "$_sei_mode" "extraction de $_sei_arc impossible" "Synapse : extraction de $_sei_arc échouée" note || return 0
  }
  _sei_bin=$(find "$_sei_tmp/extract" -type f -name sy | head -n 1 || true)
  if [ -z "$_sei_bin" ] || [ ! -f "$_sei_bin" ]; then
    rm -rf "$_sei_tmp"
    sy_abort_or_log "$_sei_mode" "binaire sy introuvable dans $_sei_arc" "Synapse : binaire sy introuvable dans $_sei_arc" note || return 0
  fi
  mkdir -p "$(dirname "$_sei_dest")" "$UP_STATE"
  if ! { cp "$_sei_bin" "$_sei_dest.new" && chmod +x "$_sei_dest.new" && mv -f "$_sei_dest.new" "$_sei_dest"; }; then
    rm -f "$_sei_dest.new"
    rm -rf "$_sei_tmp"
    sy_abort_or_log "$_sei_mode" "impossible d'écrire $(tilde "$_sei_dest")" "Synapse : écriture de $(tilde "$_sei_dest") impossible" note || return 0
  fi
  printf '%s\n' "$_sei_want" >"$UP_STATE/synapse-release-sha"
  rm -rf "$_sei_tmp"
  if [ "$_sei_mode" = direct ]; then
    ok "sy installé dans $(tilde "$_sei_dest") ($_sei_arc, SHA-256 vérifié)"
    case ":$PATH:" in *":$(dirname "$_sei_dest"):"*) ;; *) say "  • ajoute $(tilde "$(dirname "$_sei_dest")") au PATH si nécessaire" ;; esac
  else
    up_note "Synapse mis à jour ($_sei_arc, SHA-256 vérifié) dans $(tilde "$_sei_dest")"
  fi
}

# install_sy_release [direct|update] : télécharge, vérifie et installe sy depuis les releases GitHub.
install_sy_release() {
  _isr_mode="${1:-direct}"
  if _isr_app=$(sy_managed_by_app); then
    [ "$_isr_mode" = direct ] && ok "sy est déjà géré par l'app desktop Synapse ($(tilde "$_isr_app")) — binaire autonome non installé"
    [ "$_isr_mode" = direct ] || up_log "Synapse : géré par $(tilde "$_isr_app"), mise à jour binaire sautée"
    return 0
  fi
  _isr_asset=$(sy_release_asset) || {
    sy_abort_or_log "$_isr_mode" "plateforme non supportée pour les binaires sy (${SYNAPSE_PLATFORM:-$(uname -s):$(uname -m)})" \
      "Synapse : plateforme sans binaire précompilé, mise à jour release sautée" log || return 0
  }
  _isr_base="${SYNAPSE_RELEASE_BASE_URL:-https://github.com/9Chrk/synapse/releases/latest/download}"
  _isr_base="${_isr_base%/}"
  _isr_dest=$(sy_install_dest)
  _isr_tmp=$(mktemp -d "${TMPDIR:-/tmp}/brain-sy.XXXXXX") || return 1
  sy_download "$_isr_base/SHA256SUMS" "$_isr_tmp/SHA256SUMS" 2>/dev/null || {
    rm -rf "$_isr_tmp"
    sy_abort_or_log "$_isr_mode" "impossible de télécharger SHA256SUMS depuis $_isr_base" "Synapse : téléchargement de SHA256SUMS impossible (réseau ?)" log || return 0
  }
  _isr_want=$(sy_parse_checksum "$_isr_asset" "$_isr_tmp/SHA256SUMS") || {
    rm -rf "$_isr_tmp"
    sy_abort_or_log "$_isr_mode" "empreinte SHA-256 absente ou invalide pour $_isr_asset" "Synapse : empreinte SHA-256 absente pour $_isr_asset" note || return 0
  }
  if [ -x "$_isr_dest" ] && [ "$_isr_want" = "$(cat "$UP_STATE/synapse-release-sha" 2>/dev/null)" ]; then
    rm -rf "$_isr_tmp"
    [ "$_isr_mode" = direct ] && ok "sy déjà à jour dans $(tilde "$_isr_dest") (SHA-256 vérifié)"
    return 0
  fi
  [ "$DRY" != 1 ] || { rm -rf "$_isr_tmp"; say "${D}[dry-run] installerait $_isr_asset vers $(tilde "$_isr_dest")${N}"; return 0; }
  sy_download "$_isr_base/$_isr_asset" "$_isr_tmp/$_isr_asset" 2>/dev/null || {
    rm -rf "$_isr_tmp"
    sy_abort_or_log "$_isr_mode" "impossible de télécharger $_isr_asset depuis $_isr_base" "Synapse : téléchargement de $_isr_asset impossible (réseau ?)" log || return 0
  }
  sy_extract_and_install "$_isr_tmp" "$_isr_asset" "$_isr_dest" "$_isr_want" "$_isr_mode"
}

# cmd_install_sy : brain install-sy — installe ou met à jour sy depuis les releases GitHub.
cmd_install_sy() {
  load_profile >/dev/null 2>&1 || defaults
  install_sy_release direct
}

# sy_bin_path : retourne le chemin exécutable de sy (SY_BIN, PATH, ~/.local/bin, ~/.cargo/bin ou .app).
sy_bin_path() {
  if [ -n "${SY_BIN:-}" ]; then
    [ -x "$SY_BIN" ] && [ ! -d "$SY_BIN" ] && { printf '%s' "$SY_BIN"; return 0; }
    have "$SY_BIN" && { command -v "$SY_BIN"; return 0; }
    return 1
  fi
  have sy && { _sbp=$(command -v sy); [ ! -d "$_sbp" ] && { printf '%s' "$_sbp"; return 0; }; }
  for _sbp_c in "$HOME/.local/bin/sy" "$HOME/.cargo/bin/sy" \
    "${SYNAPSE_APP_DIR:+$SYNAPSE_APP_DIR/Contents/MacOS/sy}" \
    "/Applications/Synapse.app/Contents/MacOS/sy" \
    "$HOME/Applications/Synapse.app/Contents/MacOS/sy"; do
    [ -n "$_sbp_c" ] && [ -x "$_sbp_c" ] && [ ! -d "$_sbp_c" ] && { printf '%s' "$_sbp_c"; return 0; }
  done
  return 1
}

# sy_supports_mcp : vrai (0) si le binaire sy expose le serveur MCP natif (`sy mcp`).
sy_supports_mcp() {
  _ssm_sy=$(sy_bin_path) || return 1
  "$_ssm_sy" mcp --help >/dev/null 2>&1
}
