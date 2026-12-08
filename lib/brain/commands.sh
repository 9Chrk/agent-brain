# shellcheck shell=sh disable=SC2034,SC2119,SC2120
# Commandes de brain : apply, setup, status, list, uninstall.
# Module de brain : sourcé par le script brain, pas exécuté seul. Les variables et fonctions
# sont partagées entre modules, d'où les avertissements SC2034 / SC2119 / SC2120 désactivés.

# ───────────────────────────── commandes ─────────────────────────────
cmd_apply() {
  load_profile || die "aucun profil ($(tilde "$PROFILE")) : lance d'abord brain setup"
  normalize
  ensure_merge_driver
  printf '%sagent-brain%s · profil %s\n' "$B" "$N" "$(tilde "$PROFILE")"
  build_charter
  setup_da
  build_skills
  new_skills_hint
  setup_vaults
  setup_mcp
  setup_hooks
  record_applied
  next_steps
}

new_skills_hint() { # signale les skills ajoutées au dépôt que le profil ne couvre pas encore
  [ "$SKILLS" = all ] || has_word "$SKILLS" other && return 0
  _u=$(unpacked_skills | tr '\n' ' ' | sed 's/ $//')
  [ -z "$_u" ] || say "${D}ℹ skills non classées disponibles : $_u (brain setup → pack « Autres », ou range-les dans modules/skill-packs.txt)${N}"
  return 0
}

# first_run_intro : accueil concret affiché lors de la toute première installation,
# pour expliquer sans jargon ce qu'agent-brain apporte à quelqu'un qui part de zéro.
first_run_intro() {
  [ "$YES" = 0 ] || return 0
  printf '\n%s◆ Bienvenue dans agent-brain%s\n\n' "$B$C" "$N"
  say "Si tes agents IA (Claude Code, Codex…) travaillent aujourd'hui « nus », sans"
  say "charte, sans skills ni hooks, voici concrètement ce que tu gagnes en 2 minutes :"
  say ""
  printf "  %s1. Une vraie méthode d’ingénieur%s\n" "$B" "$N"
  say "     Fini les agents qui codent n'importe comment sur main : ils cadrent avant"
  say "     d'écrire, travaillent sur branche + PR, découpent proprement, écrivent"
  say "     les tests et vérifient en local avant de dire « c'est bon »."
  printf "  %s2. Des hooks garde-fous automatiques%s\n" "$B" "$N"
  say "     Tes agents ne peuvent plus lire un .env, fuiter une clé API, lancer un"
  say "     push --force sur main ou glisser un « Co-Authored-By: AI ». Ton code est"
  say "     formaté automatiquement après chaque édition."
  printf "  %s3. Des skills prêtes à l’emploi%s\n" "$B" "$N"
  say "     Debug méthodique, TDD, bootstrap complet de projet, direction artistique"
  say "     et maquettes avant le front, diagrammes Mermaid, revues de code et d'impact."
  printf "  %s4. Une mémoire durable & multi-machines (optionnelle)%s\n" "$B" "$N"
  say "     Branche un coffre Obsidian pour que tes agents retiennent tes décisions"
  say "     techniques, runbooks et préférences — et retrouve le même cerveau d'un"
  say "     PC à l'autre sans rien reconfigurer."
  say ""
  say "${D}Tout est modulaire, réversible (brain uninstall) et rien n'est écrasé sans ton accord.${N}"
  if [ -t 0 ] && [ -z "${BRAIN_TTY:-}" ]; then
    printf '\n%sAppuie sur Entrée pour lancer la configuration… %s' "$G" "$N"
    ask_raw _dummy
  fi
}

# Questionnaire : une suite d'écrans. Dans l'interface plein écran, ← revient à l'écran précédent
# et → / Entrée avance ; les écrans sans objet (coffres quand MEMORY=none…) sont sautés.
# screen_charter : écran 2, fragments de charte optionnels (SHOWN=0 s'il n'y en a aucun).
screen_charter() {
  _def=""
  for _m in $(charter_option_ids); do has_word "$CHARTER" "$_m" && _def=$(add_word "$_def" "$_m"); done
  _ifs=$IFS
  IFS='
'
  # shellcheck disable=SC2046
  set -- $(charter_options)
  IFS=$_ifs
  if [ $# = 0 ]; then SHOWN=0; return 0; fi
  _extra=$_def
  choose_multi _extra "2/7 · Quelles règles ajouter à la charte de base (tokens, sessions, sécurité, AGENTS.md de projet) ?" "$_def" "$@"
  [ "$NAV" = back ] || CHARTER="core${_extra:+ $_extra}"
}

# screen_skills : écran 5, packs de skills (SKILLS=all quand tous sont cochés).
screen_skills() {
  _def=$SKILLS
  [ "$SKILLS" = all ] && _def=$(pack_ids | tr '\n' ' ')
  _ifs=$IFS
  IFS='
'
  # shellcheck disable=SC2046
  set -- $(pack_options)
  IFS=$_ifs
  _sk=$SKILLS
  choose_multi _sk "5/7 · Quels packs de skills installer ? ($(all_skills | wc -l | tr -d ' ') skills au total)" "$_def" "$@"
  [ "$NAV" != back ] || return 0
  SKILLS=${_sk:-none}
  # shellcheck disable=SC2086 # découpage voulu : un pack par ligne
  [ "$(printf '%s\n' $SKILLS | sort | tr '\n' ' ')" = "$(pack_ids | sort | tr '\n' ' ')" ] && SKILLS=all
  return 0
}

# screen_mcp : écran de sélection du serveur MCP (sy mcp natif si disponible, sinon repli mcp-obsidian).
screen_mcp() {
  [ "$MEMORY" != none ] || { MCP=no SHOWN=0; return 0; }
  _mc_hint="mcp-obsidian, demande Node.js — ou sy mcp sans Node"
  sy_supports_mcp && _mc_hint="serveur MCP natif Synapse « sy mcp », zéro Node"
  choose_one MCP "   Brancher les coffres aux agents via un serveur MCP ($_mc_hint) ?" "$([ "$MCP" = yes ] && echo yes || echo no)" \
    "yes|Oui : activer le serveur MCP pour les coffres" "no|Non : les agents écrivent directement dans les dossiers"
}

# screen_confirm : écran 7, résumé de la configuration puis confirmation (GO=yes|no).
screen_confirm() {
  HOOKS=$HK
  [ "$SYN" = yes ] && HOOKS=$(add_word "$HOOKS" synapse)
  normalize >/dev/null
  if [ "$TUI" = 1 ]; then TUI_NOTE=$(B="" C="" N="" summary | sed 1,2d); else summary; fi
  GO=yes
  choose_one GO "7/7 · Appliquer cette configuration ?" yes "yes|Oui, écrire le profil et appliquer" "no|Non, quitter sans rien changer"
}

setup_screen() { # setup_screen N : pose la question N ; SHOWN=0 si elle ne s'applique pas
  SHOWN=1
  case "$1" in
    1 | 2 | 3 | 4 | 5) fork_screen "$1" ;;
    6) STEP=1
      choose_multi CLIENTS "1/7 · Quels agents configurer ?" "$CLIENTS" \
        "claude|Claude Code (~/.claude)" \
        "codex|Codex (~/.codex)" \
        "gemini|Gemini CLI (~/.gemini)" \
        "cursor|Cursor (~/.cursor)" \
        "agents|Agents compatibles AGENTS.md (~/.config/agents)" ;;
    7) STEP=2; screen_charter ;;
    8) STEP=2
      choose_one DA_MODE "   Direction artistique personnelle (goûts visuels globaux) ?" "$DA_MODE" \
        "repo|Garder la DA du dépôt (recommandé : base minimaliste de départ, synchronisée entre tes machines via Git)" \
        "local-starter|Copier la DA de départ en local (~/.config/agent-brain/da-personnelle.md, modifiable hors Git)" \
        "local-blank|Partir d'une DA vierge en local (~/.config/agent-brain/da-personnelle.md)" ;;
    9) STEP=3
      choose_one MEMORY "3/7 · Mémoire Obsidian pour les agents ?" "$MEMORY" \
        "none|Aucune" \
        "agent|Un coffre de mémoire technique (décisions, runbooks, API)" \
        "agent+personal|Mémoire technique + coffre personnel (préférences, cours, idées)" ;;
    10) STEP=3; [ "$MEMORY" != none ] || { SHOWN=0; return 0; }
      ask_text OBSIDIAN_HOME "   Dossier qui contient les coffres" "$(tilde "$OBSIDIAN_HOME")" ;;
    11) STEP=3; [ "$MEMORY" != none ] || { SHOWN=0; return 0; }
      ask_text AGENT_VAULT "   Nom du coffre de mémoire technique" "$AGENT_VAULT" ;;
    12) STEP=3; [ "$MEMORY" != none ] || { SHOWN=0; return 0; }
      ask_text AGENT_VAULT_GIT "   URL git de ce coffre s'il existe déjà (sinon Entrée : coffre neuf ; « - » pour vider)" "$AGENT_VAULT_GIT" ;;
    13) STEP=3; [ "$MEMORY" = agent+personal ] || { SHOWN=0; return 0; }
      ask_text PERSONAL_VAULT "   Nom du coffre personnel" "$PERSONAL_VAULT" ;;
    14) STEP=3; [ "$MEMORY" = agent+personal ] || { SHOWN=0; return 0; }
      ask_text PERSONAL_VAULT_GIT "   URL git de ce coffre s'il existe déjà (sinon Entrée : coffre neuf ; « - » pour vider)" "$PERSONAL_VAULT_GIT" ;;
    15) STEP=3; [ "$MEMORY" != none ] || { SHOWN=0; return 0; }
      ask_text EXTRA_VAULTS "   Autres coffres vides à créer (noms séparés par des espaces, « - » pour aucun)" "$EXTRA_VAULTS" ;;
    16) STEP=3; screen_mcp ;;
    17) STEP=4; [ "$MEMORY" != none ] || { SYN=no SHOWN=0; return 0; }
      choose_one SYN "4/7 · Capturer automatiquement les sessions vers les coffres avec Synapse (sy) ?" "$SYN" \
        "no|Non" "yes|Oui : hooks de capture, contexte au démarrage et garde-fou sy" ;;
    18) STEP=4; [ "$SYN" = yes ] || { SHOWN=0; return 0; }
      ask_text SYNAPSE_SRC "   Clone Synapse à tenir à jour (pull + recompilation de sy au démarrage ; Entrée : aucun, « - » pour vider)" "$(tilde "$SYNAPSE_SRC")" ;;
    19) STEP=5; screen_skills ;;
    20) STEP=6
      choose_multi HK "6/7 · Quels hooks brancher dans les agents ?" "$HK" \
        "format|$(hook_group_label format)|$(hook_scripts format | tr '\n' ' ')" \
        "guards|$(hook_group_label guards)|bloquent le dangereux, avertissent sinon ; seuils dans hooks/hooks.conf" ;;
    21) STEP=7; screen_confirm ;;
  esac
  return 0
}

cmd_setup() {
  _first_run=0
  load_profile || _first_run=1
  init_fork_state
  [ "$_first_run" = 1 ] && first_run_intro
  tui_start
  _intro="Chaque question a une valeur par défaut. Rien n'est écrasé : un fichier existant non géré par brain est laissé tel quel."
  if [ "$YES" = 0 ] && ! have jq; then
    _jq_w="⚠ jq absent : installe-le ($(install_hint jq)) sinon les hooks ne seront pas fusionnés."
    _intro="$_jq_w
$_intro"
    [ "$TUI" = 1 ] || warn "$_jq_w"
  fi
  if [ "$TUI" = 1 ]; then TUI_NOTE=$_intro; else
    printf '%sagent-brain · configuration%s\n' "$B$C" "$N"
    say "Chaque question a une valeur par défaut. Rien n'est écrasé : un fichier existant non géré par brain est laissé tel quel. (Entrée garde la valeur par défaut.)"
  fi
  SYN=no GO=yes HK=""
  has_word "$HOOKS" synapse && SYN=yes
  for _g in format guards; do has_word "$HOOKS" "$_g" && HK=$(add_word "$HK" "$_g"); done

  _first=1
  [ "$FORK_NEEDED" = 1 ] || _first=6
  _scr=$_first _dir=1 _last=21
  while [ "$_scr" -le "$_last" ]; do
    NAV=next
    if [ "$_scr" -gt "$_first" ]; then CAN_BACK=1; else CAN_BACK=0; fi
    setup_screen "$_scr"
    if [ "$SHOWN" = 1 ]; then
      if [ "$NAV" = back ]; then _dir=-1; else _dir=1; fi
    fi
    _scr=$((_scr + _dir))
    [ "$_scr" -ge "$_first" ] || { _scr=$_first _dir=1; }
  done

  [ "$GO" = yes ] || { tui_end; say "Rien n'a été modifié."; exit 0; }
  if [ "$TUI" = 1 ]; then tui_end; printf '\033[2J\033[H%s◆ agent-brain%s  %sinstallation%s\n\n' "$B$C" "$N" "$D" "$N"; fi
  apply_fork_conf
  normalize
  save_profile
  if [ "$DRY" = 1 ]; then
    # Le profil n'a pas été écrit : on applique celui qu'on vient de construire.
    build_charter; setup_da; build_skills; new_skills_hint; setup_vaults; setup_mcp; setup_hooks; next_steps
  else
    cmd_apply
  fi
}

cmd_status() {
  if load_profile; then normalize; printf '%sProfil%s %s\n' "$B" "$N" "$(tilde "$PROFILE")"; summary; else say "Aucun profil : brain setup"; defaults; fi
  title "État"
  for _cl in $ALL_CLIENTS; do
    case "$_cl" in
      claude | codex) ;;
      *)
        _cp=$(client_charter_path "$_cl")
        _sd=$(client_skills_dir "$_cl")
        has_word "$CLIENTS" "$_cl" || [ -e "$_cp" ] || [ -L "$_cp" ] || [ -e "$_sd" ] || [ -L "$_sd" ] || continue
        ;;
    esac
    for _p in "$(client_charter_path "$_cl")" "$(client_skills_dir "$_cl")"; do
      if owned "$_p"; then ok "$(tilde "$_p") → $(tilde "$(readlink "$_p")")"
      elif [ -L "$_p" ]; then skip "$(tilde "$_p") → $(readlink "$_p") (hors brain)"
      elif [ -d "$_p" ]; then skip "$(tilde "$_p") dossier ($(find "$_p" -maxdepth 1 -type l 2>/dev/null | while read -r _l; do owned "$_l" && echo x; done | wc -l | tr -d ' ') skills reliées par brain)"
      elif [ -e "$_p" ]; then skip "$(tilde "$_p") fichier non géré"
      else skip "$(tilde "$_p") absent"; fi
    done
  done
  for _f in "$CLAUDE_HOME/settings.json" "$CODEX_DIR/hooks.json"; do
    [ -f "$_f" ] || continue
    _n=$(grep -c "$AGENTS_HOME/hooks/\|/\.agents/hooks/" "$_f" 2>/dev/null || true)
    say "  hooks brain dans $(tilde "$_f") : ${_n:-0}"
  done
  update_status
  title "Outils"
  for _t in git jq claude codex gemini sy npx ruff prettier agent-browser; do
    if have "$_t"; then ok "$_t"; else skip "$_t absent"; fi
  done
}

cmd_list() {
  title "Modules de charte (charter/)"
  charter_files | while IFS= read -r _f; do
    _id=$(charter_id "$_f")
    case "$(charter_kind "$_f")" in
      header) continue ;;
      core) _how="toujours" ;;
      auto) case "$_id" in obsidian) _how="MEMORY=agent" ;; personal) _how="MEMORY=agent+personal" ;; synapse) _how="HOOKS=synapse" ;; guards) _how="HOOKS=guards" ;; *) _how="automatique" ;; esac ;;
      *) _how="au choix, étape 2" ;;
    esac
    printf '  %s%-9s%s %s %s(%s)%s\n' "$B" "$_id" "$N" "$(charter_label "$_f")" "$D" "$_how" "$N"
  done
  title "Packs de skills (modules/skill-packs.txt, « other » = skills non classées)"
  pack_lines | while IFS='|' read -r _id _lb _sk; do printf '  %s%-8s%s %s\n  %s         %s%s\n' "$B" "$_id" "$N" "$_lb" "$D" "$_sk" "$N"; done
  title "Hooks (hooks/*.sy.json)"
  for _g in format guards synapse; do
    printf '  %s%-8s%s %s\n' "$B" "$_g" "$N" "$(hook_group_label "$_g")"
    say "  ${D}         $(hook_scripts "$_g" | sed 's/\.sh$//' | tr '\n' ' ')${N}"
  done
}

cmd_uninstall() {
  title "Désinstallation (liens et hooks posés par brain ; coffres et profil conservés)"
  for _cl in $ALL_CLIENTS; do
    _cp=$(client_charter_path "$_cl")
    _sd=$(client_skills_dir "$_cl")
    unlink_owned "$_cp"
    unlink_owned "$_sd"
    if [ -d "$_sd" ] && [ ! -L "$_sd" ]; then for _l in "$_sd"/*; do unlink_owned "$_l"; done; fi
  done
  HOOKS=""
  [ -f "$CLAUDE_HOME/settings.json" ] && merge_hooks "$CLAUDE_HOME/settings.json" '{}'
  [ -f "$CODEX_DIR/hooks.json" ] && merge_hooks "$CODEX_DIR/hooks.json" '{}'
  say "Serveurs MCP éventuels à retirer à la main : claude mcp remove -s user obsidian ; section [mcp_servers.obsidian] de ~/.codex/config.toml (ou mcpServers dans ~/.gemini/settings.json / ~/.cursor/mcp.json)."
}
