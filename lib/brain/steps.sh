# shellcheck shell=sh disable=SC2034,SC2119,SC2120
# Étapes d'application : liens, charte, skills, gabarits, coffres.
# Module de brain : sourcé par le script brain, pas exécuté seul. Les variables et fonctions
# sont partagées entre modules, d'où les avertissements SC2034 / SC2119 / SC2120 désactivés.

# ───────────────────────────── liens ─────────────────────────────
owned() { # le lien $1 pointe-t-il dans AGENTS_HOME (donc posé par nous) ?
  [ -L "$1" ] || return 1
  _t=$(readlink "$1")
  for _h in "$AGENTS_HOME" "$(cd "$AGENTS_HOME" && pwd -P)" "$HOME/.agents"; do
    case "$_t" in "$_h" | "$_h"/*) return 0 ;; esac
  done
  return 1
}

link() { # link CIBLE LIEN
  if [ -L "$2" ] && [ "$(readlink "$2")" = "$1" ]; then skip "$(tilde "$2") déjà relié"; return; fi
  if owned "$2"; then
    run ln -sfn "$1" "$2" && ok "$(tilde "$2") → $(tilde "$1") (mis à jour)"
  elif [ -e "$2" ] || [ -L "$2" ]; then
    if [ "$FORCE" = 1 ]; then
      run mv "$2" "$2.bak-$STAMP" && run ln -s "$1" "$2" && ok "$(tilde "$2") → $(tilde "$1") (ancien : .bak-$STAMP)"
    else
      warn "$(tilde "$2") existe déjà et n'est pas géré par brain : laissé tel quel (relancer avec --force pour le sauvegarder et le remplacer)"
    fi
  else
    run mkdir -p "$(dirname "$2")" && run ln -s "$1" "$2" && ok "$(tilde "$2") → $(tilde "$1")"
  fi
}

unlink_owned() { if owned "$1"; then run rm "$1" && ok "retiré : $(tilde "$1")"; fi; }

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
      if [ -f "$AGENTS_HOME/skills/$_s/SKILL.md" ]; then ln -s "$AGENTS_HOME/skills/$_s" "$BUILD/skills/$_s"; else warn "skill absente du dépôt : $_s"; fi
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

