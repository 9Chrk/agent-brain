# shellcheck shell=sh disable=SC2034,SC2119,SC2120
# Diagnostic des prérequis, liens, JSON de hooks et journaux Synapse (`brain doctor`).
# Module de brain : sourcé par le script brain, pas exécuté seul.

detect_pkg_mgr() {
  for _pm in brew apt-get dnf pacman winget; do
    if have "$_pm"; then
      printf '%s' "$_pm"
      return 0
    fi
  done
  return 0
}

install_hint() { # install_hint OUTIL [PKG_MGR]
  _ih_tool="$1"
  _ih_pm="${2:-$(detect_pkg_mgr)}"
  case "$_ih_tool" in
    agent-browser | prettier) printf 'npm install -g %s' "$_ih_tool"; return 0 ;;
    rustfmt) printf 'rustup component add rustfmt'; return 0 ;;
  esac
  case "$_ih_pm:$_ih_tool" in
    brew:*) printf 'brew install %s' "$_ih_tool" ;;
    apt-get:ruff) printf 'pipx install ruff  # ou python3 -m pip install ruff' ;;
    apt-get:*) printf 'sudo apt install %s' "$_ih_tool" ;;
    dnf:*) printf 'sudo dnf install %s' "$_ih_tool" ;;
    pacman:*) printf 'sudo pacman -S %s' "$_ih_tool" ;;
    winget:jq) printf 'winget install jqlang.jq' ;;
    winget:git) printf 'winget install Git.Git' ;;
    winget:*) printf 'winget install %s' "$_ih_tool" ;;
    *) printf 'installe « %s » via ton gestionnaire de paquets' "$_ih_tool" ;;
  esac
}

doc_find_sy() {
  if [ -n "${SY_BIN:-}" ]; then
    [ -x "$SY_BIN" ] && [ ! -d "$SY_BIN" ] && { printf '%s' "$SY_BIN"; return 0; }
    have "$SY_BIN" && { command -v "$SY_BIN"; return 0; }
    return 1
  fi
  have sy && { command -v sy; return 0; }
  for _dfs_c in "$HOME/.local/bin/sy" "$HOME/.cargo/bin/sy" \
    "${SYNAPSE_APP_DIR:+$SYNAPSE_APP_DIR/Contents/MacOS/sy}" \
    "/Applications/Synapse.app/Contents/MacOS/sy" "$HOME/Applications/Synapse.app/Contents/MacOS/sy"; do
    [ -n "$_dfs_c" ] && [ -x "$_dfs_c" ] && [ ! -d "$_dfs_c" ] && { printf '%s' "$_dfs_c"; return 0; }
  done
  return 1
}

doc_check_sy() {
  _dcs_sy=$(doc_find_sy) || {
    if has_word "$HOOKS" synapse; then
      warn "sy : introuvable (requis par le groupe synapse ; lance « brain install-sy » ou https://github.com/9Chrk/synapse)"
    else
      skip "sy : non installé (optionnel tant que synapse est désactivé)"
    fi
    return 0
  }
  _dcs_ver=$("$_dcs_sy" --version 2>/dev/null | head -n 1 || true)
  _dcs_path=""
  have sy || _dcs_path=" (hors PATH : ajoute $(dirname "$_dcs_sy") au PATH)"
  ok "sy : $_dcs_sy${_dcs_ver:+ ($_dcs_ver)}$_dcs_path"
}

doc_check_links() {
  for _dcl_p in "$CLAUDE_HOME/CLAUDE.md" "$CLAUDE_HOME/skills" "$CODEX_DIR/AGENTS.md" "$CODEX_DIR/skills"; do
    if [ -L "$_dcl_p" ] && [ ! -e "$_dcl_p" ]; then
      warn "lien cassé : $(tilde "$_dcl_p") → $(readlink "$_dcl_p" 2>/dev/null || true)"
    elif owned "$_dcl_p"; then
      if [ -L "$_dcl_p" ]; then ok "lien : $(tilde "$_dcl_p")"; else ok "copie gérée : $(tilde "$_dcl_p")"; fi
    fi
  done
}

doc_check_json() {
  for _dcj_f in "$CLAUDE_HOME/settings.json" "$CODEX_DIR/hooks.json"; do
    [ -f "$_dcj_f" ] || continue
    if have jq; then
      if jq empty "$_dcj_f" >/dev/null 2>&1; then
        ok "JSON valide : $(tilde "$_dcj_f")"
      else
        warn "JSON corrompu : $(tilde "$_dcj_f")"
        DOC_ERR=$((DOC_ERR + 1))
      fi
    elif have node; then
      if node -e 'JSON.parse(require("fs").readFileSync(process.argv[1],"utf8"))' "$_dcj_f" >/dev/null 2>&1; then
        ok "JSON valide : $(tilde "$_dcj_f")"
      else
        warn "JSON corrompu : $(tilde "$_dcj_f")"
        DOC_ERR=$((DOC_ERR + 1))
      fi
    else
      skip "JSON non vérifié (jq absent) : $(tilde "$_dcj_f")"
    fi
  done
}

doc_check_diag() {
  _dcd_log="${SY_HOOK_LOG:-${XDG_STATE_HOME:-$HOME/.local/state}/synapse/hook-diagnostics.log}"
  [ -s "$_dcd_log" ] || { ok "journal hooks Synapse : aucune erreur récente"; return 0; }
  _dcd_err=$(grep -cE 'exec_error|capture_timeout|binary_missing' "$_dcd_log" 2>/dev/null || true)
  if [ "${_dcd_err:-0}" -gt 0 ]; then
    warn "hook-diagnostics.log : $_dcd_err erreur(s) enregistrée(s) ($(tilde "$_dcd_log"))"
    tail -n 3 "$_dcd_log" | while IFS= read -r _dcd_l; do say "    $_dcd_l"; done
  else
    ok "journal hooks Synapse : $(wc -l <"$_dcd_log" | tr -d ' ') entrée(s), aucune erreur"
  fi
}

doc_check_optional() {
  _dco_pm="$1"
  for _dco_cl in $CLIENTS; do
    if have "$_dco_cl"; then ok "client $_dco_cl : $(command -v "$_dco_cl")"; else skip "client $_dco_cl : absent du PATH"; fi
  done
  if have npx; then ok "npx / Node : $(node -v 2>/dev/null || command -v npx)"; else skip "npx : absent (requis seulement pour mcp-obsidian)"; fi
  if [ "$SKILLS" = all ] || has_word "$SKILLS" web || has_word "$CHARTER" browser; then
    if have agent-browser; then ok "agent-browser : $(command -v agent-browser)"; else warn "agent-browser : absent — $(install_hint agent-browser "$_dco_pm")"; fi
  fi
  if has_word "$HOOKS" format; then
    for _dco_fmt in ruff prettier rustfmt shfmt; do
      if have "$_dco_fmt"; then ok "formateur $_dco_fmt : $(command -v "$_dco_fmt")"; else skip "formateur $_dco_fmt : absent — $(install_hint "$_dco_fmt" "$_dco_pm")"; fi
    done
  fi
  if have shellcheck; then ok "shellcheck : $(command -v shellcheck)"; else skip "shellcheck : absent — $(install_hint shellcheck "$_dco_pm")"; fi
}

cmd_doctor() {
  DOC_ERR=0
  _doc_pm=$(detect_pkg_mgr)
  _doc_prof="aucun (lance brain setup)"
  if load_profile; then normalize; _doc_prof="$(tilde "$PROFILE")"; fi
  printf '%sagent-brain doctor%s · %s %s · paquet : %s · profil : %s\n' \
    "$B" "$N" "$(uname -s)" "$(uname -m)" "${_doc_pm:-inconnu}" "$_doc_prof"
  title "Prérequis"
  if have git; then ok "git : $(git --version 2>/dev/null)"; else
    warn "git : manquant (critique) — $(install_hint git "$_doc_pm")"
    DOC_ERR=$((DOC_ERR + 1))
  fi
  if have jq; then
    ok "jq : $(jq --version 2>/dev/null || echo présent)"
  elif [ -n "$HOOKS" ]; then
    warn "jq : manquant (requis pour fusionner les hooks) — $(install_hint jq "$_doc_pm")"
    DOC_ERR=$((DOC_ERR + 1))
  else
    skip "jq : absent — $(install_hint jq "$_doc_pm")"
  fi
  doc_check_optional "$_doc_pm"
  title "Synapse, liens et hooks"
  doc_check_sy
  doc_check_links
  doc_check_json
  doc_check_diag
  [ "$DOC_ERR" = 0 ] && { ok "Diagnostic sain"; return 0; }
  warn "Diagnostic : $DOC_ERR prérequis critique(s) à corriger"
  return 1
}
