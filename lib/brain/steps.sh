# shellcheck shell=sh disable=SC2034,SC2119,SC2120
# Étapes d'application : liens, charte, skills, gabarits, coffres.
# Module de brain : sourcé par le script brain, pas exécuté seul. Les variables et fonctions
# sont partagées entre modules, d'où les avertissements SC2034 / SC2119 / SC2120 désactivés.

# ───────────────────────────── liens ─────────────────────────────
owned() { # $1 est-il un lien vers AGENTS_HOME ou une copie gérée intacte (donc posé par nous) ?
  [ -L "$1" ] || { copy_owned "$1"; return; }
  _t=$(readlink "$1")
  for _h in "$AGENTS_HOME" "$(cd "$AGENTS_HOME" && pwd -P)" "$HOME/.agents"; do
    case "$_t" in "$_h" | "$_h"/*) return 0 ;; esac
  done
  return 1
}

link() { # link CIBLE LIEN (lien symbolique, ou copie gérée si les liens sont impossibles)
  if [ -L "$2" ] && [ "$(readlink "$2")" = "$1" ]; then skip "$(tilde "$2") déjà relié"; return; fi
  if copy_current "$1" "$2"; then skip "$(tilde "$2") déjà copié (copie gérée)"; return; fi
  if owned "$2"; then
    replace_owned "$1" "$2" && ok "$(tilde "$2") → $(tilde "$1") (mis à jour)"
  elif [ -e "$2" ] || [ -L "$2" ]; then
    if [ "$FORCE" = 1 ]; then
      run mv "$2" "$2.bak-$STAMP" && place_link "$1" "$2" && ok "$(tilde "$2") → $(tilde "$1") (ancien : .bak-$STAMP)"
    else
      warn "$(tilde "$2") existe déjà et n'est pas géré par brain (ou copie gérée modifiée) : laissé tel quel (relancer avec --force pour le sauvegarder et le remplacer)"
    fi
  else
    run mkdir -p "$(dirname "$2")" && place_link "$1" "$2" && ok "$(tilde "$2") → $(tilde "$1")"
  fi
}

unlink_owned() { if owned "$1"; then remove_owned "$1" && ok "retiré : $(tilde "$1")"; fi; }

# ───────────────────────────── étapes ─────────────────────────────
da_path() { # chemin de la DA personnelle active selon DA_MODE
  case "$DA_MODE" in
    repo) printf '%s' "$AGENTS_HOME/rules/da-personnelle.md" ;;
    *) printf '%s' "$BRAIN_CONFIG_DIR/da-personnelle.md" ;;
  esac
}

setup_da() { # initialise la DA personnelle locale si DA_MODE=local-starter ou local-blank
  [ "$DA_MODE" != repo ] || return 0
  title "DA personnelle"
  _dst="$BRAIN_CONFIG_DIR/da-personnelle.md"
  if [ -f "$_dst" ]; then skip "DA personnelle déjà présente ($(tilde "$_dst"))"; return 0; fi
  if [ "$DA_MODE" = local-starter ]; then
    _src="$AGENTS_HOME/rules/da-personnelle.md"
  else
    _src="$AGENTS_HOME/templates/da-personnelle.blank.md"
  fi
  [ -f "$_src" ] || { warn "gabarit de DA personnelle absent : $(tilde "$_src")"; return 0; }
  if [ "$DRY" = 1 ]; then
    say "${D}[dry-run] copierait $(tilde "$_src") → $(tilde "$_dst")${N}"
  else
    mkdir -p "$BRAIN_CONFIG_DIR" && cp "$_src" "$_dst" && ok "DA personnelle créée ($(tilde "$_dst"))"
  fi
}

render() { # remplace les variables de la charte
  _da=$(tilde "$(da_path)")
  _gh=${GITHUB_USER:-$(read_conf_val "$BRAIN_CONF" GITHUB_USER "9Chrk")}
  sed -e "s|{{AGENTS_HOME}}|$(tilde "$AGENTS_HOME")|g" \
    -e "s|{{DA_PERSONNELLE}}|$_da|g" \
    -e "s|{{GITHUB_USER}}|$_gh|g" \
    -e "s|{{AGENT_VAULT}}|$AGENT_VAULT|g" -e "s|{{AGENT_VAULT_PATH}}|$(tilde "$OBSIDIAN_HOME/$AGENT_VAULT")|g" \
    -e "s|{{PERSONAL_VAULT}}|$PERSONAL_VAULT|g" -e "s|{{PERSONAL_VAULT_PATH}}|$(tilde "$OBSIDIAN_HOME/$PERSONAL_VAULT")|g" \
    -e "s|{{CLIENTS_LABEL}}|$CLIENTS_LABEL|g" -e '/^<!-- brain:/d'
}

client_label() {
  case "$1" in
    claude) printf "Claude Code" ;;
    codex) printf "Codex" ;;
    gemini) printf "Gemini CLI" ;;
    cursor) printf "Cursor" ;;
    agents) printf "Agents (AGENTS.md)" ;;
    *) printf '%s' "$1" ;;
  esac
}

client_charter_path() {
  case "$1" in
    claude) printf '%s/CLAUDE.md' "$CLAUDE_HOME" ;;
    codex) printf '%s/AGENTS.md' "$CODEX_DIR" ;;
    gemini) printf '%s/GEMINI.md' "$GEMINI_HOME" ;;
    cursor) printf '%s/rules/agent-brain.mdc' "$CURSOR_DIR" ;;
    agents) printf '%s/AGENTS.md' "$AGENTS_DIR" ;;
  esac
}

client_skills_dir() {
  case "$1" in
    claude) printf '%s/skills' "$CLAUDE_HOME" ;;
    codex) printf '%s/skills' "$CODEX_DIR" ;;
    gemini) printf '%s/skills' "$GEMINI_HOME" ;;
    cursor) printf '%s/skills' "$CURSOR_DIR" ;;
    agents) printf '%s/skills' "$AGENTS_DIR" ;;
  esac
}

build_charter() {
  title "Charte"
  CLIENTS_LABEL=""
  for _cl in $CLIENTS; do
    _lb=$(client_label "$_cl")
    CLIENTS_LABEL="${CLIENTS_LABEL:+$CLIENTS_LABEL · }$_lb"
  done
  _out="$BUILD/AGENTS.md"
  for _m in $CHARTER; do
    [ "$_m" = core ] || charter_files | grep -q "/[0-9][0-9]-$_m\.md$" || warn "module de charte inconnu ignoré : $_m"
  done
  if [ "$DRY" = 1 ]; then say "${D}[dry-run] composerait $(tilde "$_out") : $CHARTER${N}"; else
    mkdir -p "$BUILD"
    charter_files | while IFS= read -r _f; do
      case "$(charter_kind "$_f")" in
        header | core) cat "$_f" ;;
        *) if has_word "$CHARTER" "$(charter_id "$_f")"; then cat "$_f"; fi ;;
      esac
    done | render | awk '/^## /{n++; sub(/^## /, "## " n ". ")} {print}' >"$_out"
    skip "charte composée ($CHARTER) : $(tilde "$_out")"
  fi
  for _cl in $ALL_CLIENTS; do
    _cp=$(client_charter_path "$_cl")
    if has_word "$CLIENTS" "$_cl"; then link "$_out" "$_cp"; else unlink_owned "$_cp"; fi
  done
}

# Relie les skills choisies dans le dossier skills d'un client.
sync_skills_for() { # sync_skills_for DOSSIER_SKILLS_DU_CLIENT
  _dst=$1
  if [ "$SKILLS" = none ] || [ -z "$SKILLS" ]; then
    unlink_owned "$_dst"
    if [ -d "$_dst" ] && [ ! -L "$_dst" ]; then for _l in "$_dst"/*; do unlink_owned "$_l"; done; fi
    return
  fi
  if [ -d "$_dst" ] && [ ! -L "$_dst" ]; then
    # Dossier réel (skills perso, plugins…) : on ajoute un lien par skill, sans toucher au reste.
    for _l in "$_dst"/*; do
      owned "$_l" || continue
      grep -qx "$(basename "$_l")" "$SKILLS_LIST" 2>/dev/null || unlink_owned "$_l"
    done
    while IFS= read -r _s; do link "$AGENTS_HOME/skills/$_s" "$_dst/$_s"; done <"$SKILLS_LIST"
  elif [ "$SKILLS" = all ]; then
    link "$AGENTS_HOME/skills" "$_dst"
  else
    link "$BUILD/skills" "$_dst"
  fi
}

build_skills() {
  title "Skills"
  if [ "$DRY" = 1 ]; then
    SKILLS_LIST=$(mktemp "${TMPDIR:-/tmp}/brain-skills.XXXXXX")
    selected_skills >"$SKILLS_LIST"
    say "${D}[dry-run] $(wc -l <"$SKILLS_LIST" | tr -d ' ') skills retenues ($SKILLS)${N}"
  else
    SKILLS_LIST="$BUILD/skills.list"
    mkdir -p "$BUILD"
    selected_skills >"$BUILD/skills.list"
    rm -rf "$BUILD/skills" && mkdir -p "$BUILD/skills"
    while IFS= read -r _s; do
      if [ -f "$AGENTS_HOME/skills/$_s/SKILL.md" ]; then if [ "$(link_mode)" = symlink ]; then ln -s "$AGENTS_HOME/skills/$_s" "$BUILD/skills/$_s"; else cp -R "$AGENTS_HOME/skills/$_s" "$BUILD/skills/$_s"; fi; else warn "skill absente du dépôt : $_s"; fi
    done <"$BUILD/skills.list"
    skip "$(wc -l <"$BUILD/skills.list" | tr -d ' ') skills retenues ($SKILLS)"
  fi
  for _cl in $ALL_CLIENTS; do
    _d=$(client_skills_dir "$_cl")
    if has_word "$CLIENTS" "$_cl"; then sync_skills_for "$_d"; else SKILLS_SAVE=$SKILLS SKILLS=none; sync_skills_for "$_d"; SKILLS=$SKILLS_SAVE; fi
  done
}

copy_template() { # copy_template SRC DST : copie sans écraser
  (cd "$1" && find . -type f ! -name .gitkeep) | while IFS= read -r _f; do
    [ -e "$2/$_f" ] && continue
    mkdir -p "$(dirname "$2/$_f")" && cp "$1/$_f" "$2/$_f"
  done
  (cd "$1" && find . -type d) | while IFS= read -r _d; do mkdir -p "$2/$_d"; done
}

ensure_vault() { # ensure_vault NOM URL_GIT GABARIT
  _p="$OBSIDIAN_HOME/$1"
  if [ -d "$_p" ]; then skip "coffre $1 déjà présent ($(tilde "$_p"))"; return; fi
  if [ -n "$2" ]; then
    have git || die "git est nécessaire pour cloner $2"
    run git clone "$2" "$_p" && ok "coffre $1 cloné depuis $2"
  elif [ "$DRY" = 1 ]; then
    say "${D}[dry-run] créerait le coffre $1 depuis le gabarit $3${N}"
  else
    mkdir -p "$_p"
    [ -n "$3" ] && copy_template "$AGENTS_HOME/vault-templates/$3" "$_p"
    ok "coffre $1 créé ($(tilde "$_p"))"
  fi
}

setup_vaults() {
  [ "$MEMORY" != none ] || [ -n "$EXTRA_VAULTS" ] || return 0
  title "Coffres Obsidian"
  [ "$MEMORY" != none ] && ensure_vault "$AGENT_VAULT" "$AGENT_VAULT_GIT" agent
  [ "$MEMORY" = agent+personal ] && ensure_vault "$PERSONAL_VAULT" "$PERSONAL_VAULT_GIT" personal
  for _v in $EXTRA_VAULTS; do ensure_vault "$_v" "" ""; done
}

ensure_merge_driver() {
  git -C "$AGENTS_HOME" rev-parse --git-dir >/dev/null 2>&1 || return 0
  if [ "$DRY" = 1 ]; then
    [ "$(git -C "$AGENTS_HOME" config --get merge.ours.driver 2>/dev/null || true)" = true ] && return 0
    say "${D}[dry-run] configurerait git merge.ours.driver=true dans $(tilde "$AGENTS_HOME")${N}"
    return 0
  fi
  git -C "$AGENTS_HOME" config merge.ours.driver true
}

dq() {
  # shellcheck disable=SC2016
  printf '"%s"' "$(printf '%s' "$1" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' -e 's/\$/\\$/g' -e 's/`/\\`/g')"
}

write_brain_conf() { # write_brain_conf GITHUB_USER AUTHOR_NAME NEW_SKILL_PREFIX EXEMPT_PATHS
  _wbc_gh="$1" _wbc_au="$2" _wbc_np="$3" _wbc_ex="$4"
  _wbc_cur=$(read_conf_val "$BRAIN_CONF" HOUSE_SKILL_PREFIXES "9chrk-")
  _wbc_hp="9chrk-"
  for _wbc_p in $_wbc_cur; do
    _wbc_hp=$(add_word "$_wbc_hp" "$_wbc_p")
  done
  if [ -n "$_wbc_np" ]; then
    _wbc_hp=$(add_word "$_wbc_hp" "$_wbc_np")
  else
    _wbc_np="9chrk-"
  fi
  if [ "$DRY" = 1 ]; then
    say "${D}[dry-run] écrirait $BRAIN_CONF (GITHUB_USER=$_wbc_gh, HOUSE_SKILL_PREFIXES=$_wbc_hp)${N}"
    return 0
  fi
  cat >"$BRAIN_CONF" <<EOF
# Identité du dépôt agent-brain (à personnaliser une seule fois après un fork).
# Ce fichier est versionné : il se synchronise automatiquement entre toutes tes machines
# (ex. MacBook et PC fixe) dès le démarrage de chaque session via \`brain update\`.

GITHUB_USER=$(dq "$_wbc_gh")
AUTHOR_NAME=$(dq "$_wbc_au")

# Préfixes des skills maison exemptées de .skill-lock.json (séparés par des espaces).
# Conserve « 9chrk- » pour garder les skills d'origine valides, et ajoute ton propre préfixe.
HOUSE_SKILL_PREFIXES=$(dq "$_wbc_hp")

# Préfixe appliqué par défaut aux nouvelles skills maison créées par 9chrk-skill-forge.
NEW_SKILL_PREFIX=$(dq "$_wbc_np")

# Chemins de projets exemptés automatiquement du cadre de workflow (séparés par « : »).
# La sécurité (git-guard, secret-guard, sy-guard) reste toujours active partout.
EXEMPT_PATHS=$(dq "$_wbc_ex")
EOF
  ok "brain.conf personnalisé : $(tilde "$BRAIN_CONF") (préfixes : $_wbc_hp)"
}

