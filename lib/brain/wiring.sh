# shellcheck shell=sh disable=SC2034,SC2119,SC2120
# Branchements des agents : serveurs MCP des coffres et hooks.
# Module de brain : sourcé par le script brain, pas exécuté seul. Les variables et fonctions
# sont partagées entre modules, d'où les avertissements SC2034 / SC2119 / SC2120 désactivés.

# --- MCP : branche les coffres via mcp-obsidian ---
mcp_claude() { # mcp_claude NOM CHEMIN
  have claude || { warn "CLI claude introuvable : serveur MCP $1 non ajouté (claude mcp add -s user $1 -- npx -y mcp-obsidian $2)"; return; }
  _cur=""
  [ -f "$HOME/.claude.json" ] && have jq && _cur=$(jq -r --arg n "$1" '.mcpServers[$n].args[-1] // empty' "$HOME/.claude.json" 2>/dev/null || true)
  if [ "$_cur" = "$2" ]; then skip "MCP Claude $1 déjà branché"; return; fi
  if [ "$DRY" = 1 ]; then say "${D}[dry-run] brancherait le MCP Claude $1 → $2${_cur:+ (remplace $_cur)}${N}"; return; fi
  if [ -n "$_cur" ]; then
    say "  MCP Claude $1 pointait vers $_cur : remplacé"
    claude mcp remove -s user "$1" >/dev/null 2>&1 || true
  fi
  claude mcp add -s user "$1" -- npx -y mcp-obsidian "$2" >/dev/null && ok "MCP Claude $1 → $(tilde "$2")"
}

mcp_codex() { # mcp_codex NOM CHEMIN
  _cfg="$CODEX_DIR/config.toml"
  if [ -f "$_cfg" ] && grep -q "^\[mcp_servers\.$1\]" "$_cfg"; then
    if awk -v s="[mcp_servers.$1]" '$0==s{f=1;next} /^\[/{f=0} f' "$_cfg" | grep -qF "\"$2\""; then
      skip "MCP Codex $1 déjà branché"
    else
      warn "MCP Codex $1 existe dans $(tilde "$_cfg") avec un autre chemin : remplace son dernier argument par \"$2\""
    fi
    return
  fi
  if [ "$DRY" = 1 ]; then say "${D}[dry-run] ajouterait [mcp_servers.$1] à $(tilde "$_cfg")${N}"; return; fi
  mkdir -p "$CODEX_DIR"
  printf '\n[mcp_servers.%s]\ncommand = "npx"\nargs = ["-y", "mcp-obsidian", "%s"]\n' "$1" "$2" >>"$_cfg"
  ok "MCP Codex $1 → $(tilde "$2")"
}

mcp_json_merge() { # mcp_json_merge FICHIER LABEL NOM CHEMIN
  _mj_f=$1 _mj_lb=$2 _mj_n=$3 _mj_p=$4
  if ! have jq; then
    warn "jq absent : MCP $_mj_lb $_mj_n non configuré dans $(tilde "$_mj_f")"
    return 0
  fi
  _mj_cur=""
  [ -f "$_mj_f" ] && _mj_cur=$(jq -r --arg n "$_mj_n" '.mcpServers[$n].args[-1] // empty' "$_mj_f" 2>/dev/null || true)
  if [ "$_mj_cur" = "$_mj_p" ]; then skip "MCP $_mj_lb $_mj_n déjà branché"; return 0; fi
  if [ "$DRY" = 1 ]; then say "${D}[dry-run] brancherait le MCP $_mj_lb $_mj_n → $_mj_p${_mj_cur:+ (remplace $_mj_cur)}${N}"; return 0; fi
  _mj_src=$_mj_f
  [ -f "$_mj_f" ] || _mj_src=/dev/null
  _mj_new=$( { [ "$_mj_src" = /dev/null ] && echo '{}' || cat "$_mj_src"; } |
    jq --arg n "$_mj_n" --arg p "$_mj_p" '.mcpServers = ((.mcpServers // {}) + {($n): {command: "npx", args: ["-y", "mcp-obsidian", $p]}})') || {
    warn "$(tilde "$_mj_f") n'est pas un JSON valide : MCP $_mj_lb $_mj_n non ajouté"
    return 0
  }
  mkdir -p "$(dirname "$_mj_f")"
  [ -f "$_mj_f" ] && cp "$_mj_f" "$_mj_f.bak-$STAMP"
  printf '%s\n' "$_mj_new" >"$_mj_f"
  ok "MCP $_mj_lb $_mj_n → $(tilde "$_mj_p")${_mj_cur:+ (remplace $_mj_cur)}"
}

mcp_gemini() { mcp_json_merge "$GEMINI_HOME/settings.json" "Gemini" "$1" "$2"; }
mcp_cursor() { mcp_json_merge "$CURSOR_DIR/mcp.json" "Cursor" "$1" "$2"; }
mcp_agents() { skip "MCP non géré automatiquement pour la cible générique agents (configure mcp-obsidian dans ton outil)"; }

# mcp_claude_synapse SY_PATH : branche le serveur MCP natif synapse (`sy mcp`) dans Claude Code.
mcp_claude_synapse() {
  have claude || { warn "CLI claude introuvable : serveur MCP synapse non ajouté (claude mcp add -s user synapse -- $1 mcp)"; return; }
  _mcs_cmd="" _mcs_args=""
  if [ -f "$HOME/.claude.json" ] && have jq; then
    _mcs_cmd=$(jq -r '.mcpServers.synapse.command // empty' "$HOME/.claude.json" 2>/dev/null || true)
    _mcs_args=$(jq -r '(.mcpServers.synapse.args // []) | join(" ")' "$HOME/.claude.json" 2>/dev/null || true)
  fi
  if [ "$_mcs_cmd" = "$1" ] && [ "$_mcs_args" = "mcp" ]; then skip "MCP Claude synapse déjà branché"; return; fi
  if [ "$DRY" = 1 ]; then say "${D}[dry-run] brancherait le MCP Claude synapse → $1 mcp${N}"; return; fi
  if [ -n "$_mcs_cmd" ]; then
    say "  MCP Claude synapse mis à jour"
    claude mcp remove -s user synapse >/dev/null 2>&1 || true
  fi
  claude mcp add -s user synapse -- "$1" mcp >/dev/null && ok "MCP Claude synapse → $(tilde "$1") mcp"
  if [ -f "$HOME/.claude.json" ] && have jq && jq -e '.mcpServers | (has("obsidian") or has("personal-vault"))' "$HOME/.claude.json" >/dev/null 2>&1; then
    say "  • anciens serveurs mcp-obsidian détectés : claude mcp remove -s user obsidian personal-vault (si inutiles)"
  fi
}

# mcp_codex_synapse SY_PATH : ajoute [mcp_servers.synapse] dans config.toml de Codex.
mcp_codex_synapse() {
  _cfg="$CODEX_DIR/config.toml"
  if [ -f "$_cfg" ] && grep -q '^\[mcp_servers\.synapse\]' "$_cfg"; then
    if awk '$0=="[mcp_servers.synapse]"{f=1;next} /^\[/{f=0} f' "$_cfg" | grep -qF "\"$1\"" &&
      awk '$0=="[mcp_servers.synapse]"{f=1;next} /^\[/{f=0} f' "$_cfg" | grep -qF '"mcp"'; then
      skip "MCP Codex synapse déjà branché"
    else
      warn "MCP Codex synapse existe dans $(tilde "$_cfg") avec une autre config : pointe vers \"$1\" args = [\"mcp\"]"
    fi
    return
  fi
  if [ "$DRY" = 1 ]; then say "${D}[dry-run] ajouterait [mcp_servers.synapse] à $(tilde "$_cfg")${N}"; return; fi
  mkdir -p "$CODEX_DIR"
  printf '\n[mcp_servers.synapse]\ncommand = "%s"\nargs = ["mcp"]\n' "$1" >>"$_cfg"
  ok "MCP Codex synapse → $(tilde "$1") mcp"
}

# mcp_json_merge_synapse FICHIER LABEL SY_PATH : fusionne mcpServers.synapse dans une config JSON.
mcp_json_merge_synapse() {
  _mjs_f=$1 _mjs_lb=$2 _mjs_s=$3
  if ! have jq; then warn "jq absent : MCP $_mjs_lb synapse non configuré dans $(tilde "$_mjs_f")"; return 0; fi
  if [ -f "$_mjs_f" ] && jq -e --arg s "$_mjs_s" '(.mcpServers.synapse.command == $s) and (.mcpServers.synapse.args == ["mcp"])' "$_mjs_f" >/dev/null 2>&1; then
    skip "MCP $_mjs_lb synapse déjà branché"; return 0
  fi
  if [ "$DRY" = 1 ]; then say "${D}[dry-run] brancherait le MCP $_mjs_lb synapse → $_mjs_s mcp${N}"; return 0; fi
  _mjs_src=$_mjs_f; [ -f "$_mjs_f" ] || _mjs_src=/dev/null
  _mjs_new=$( { [ "$_mjs_src" = /dev/null ] && echo '{}' || cat "$_mjs_src"; } |
    jq --arg s "$_mjs_s" '.mcpServers = ((.mcpServers // {}) + {"synapse": {command: $s, args: ["mcp"]}})') || {
    warn "$(tilde "$_mjs_f") n'est pas un JSON valide : MCP $_mjs_lb synapse non ajouté"; return 0
  }
  mkdir -p "$(dirname "$_mjs_f")"
  [ -f "$_mjs_f" ] && cp "$_mjs_f" "$_mjs_f.bak-$STAMP"
  printf '%s\n' "$_mjs_new" >"$_mjs_f"
  ok "MCP $_mjs_lb synapse → $(tilde "$_mjs_s") mcp"
}

# mcp_gemini_synapse SY_PATH : branche synapse dans Gemini CLI.
mcp_gemini_synapse() { mcp_json_merge_synapse "$GEMINI_HOME/settings.json" "Gemini" "$1"; }
# mcp_cursor_synapse SY_PATH : branche synapse dans Cursor.
mcp_cursor_synapse() { mcp_json_merge_synapse "$CURSOR_DIR/mcp.json" "Cursor" "$1"; }
# mcp_agents_synapse SY_PATH : indique comment configurer synapse sur AGENTS.md générique.
mcp_agents_synapse() { skip "MCP natif disponible pour agents : $1 mcp (serveur « synapse »)"; }

# setup_mcp : configure les serveurs MCP (sy mcp natif prioritaire, sinon repli mcp-obsidian).
setup_mcp() {
  [ "$MCP" = yes ] && [ "$MEMORY" != none ] || return 0
  title "Serveurs MCP"
  if _sm_sy=$(sy_bin_path) && sy_supports_mcp; then
    for _cl in $CLIENTS; do "mcp_${_cl}_synapse" "$_sm_sy"; done
    return 0
  fi
  have npx || warn "npx introuvable : installe Node.js ou Synapse (« brain install-sy » pour le MCP natif sans Node)"
  for _cl in $CLIENTS; do
    "mcp_$_cl" obsidian "$OBSIDIAN_HOME/$AGENT_VAULT"
    [ "$MEMORY" = agent+personal ] && "mcp_$_cl" personal-vault "$OBSIDIAN_HOME/$PERSONAL_VAULT"
  done
  return 0
}

# --- hooks ---
# Les gabarits hooks/claude-settings.sy.json et hooks/codex-hooks.sy.json font foi : brain n'en garde
# que les scripts des groupes choisis. Groupes : format (post-tool-format), synapse (sy-* sauf
# sy-session-start), et guards pour tous les autres — un hook ajouté demain au gabarit est proposé sans toucher au script.
# sy-session-start va dans guards : la synchro de ~/.agents et le contexte projet servent aussi sans Synapse.
hook_group() { case "$1" in post-tool-format.sh) echo format ;; sy-session-start.sh) echo guards ;; sy-*) echo synapse ;; *) echo guards ;; esac; }
hook_group_label() {
  case "$1" in
    format) printf "Formatage du fichier écrit (ruff, prettier, rustfmt, shfmt…)" ;;
    guards) printf "Garde-fous et contexte : git, secrets, auto-protection, phases, tailles, architecture, done-gate, notifications, synchro de ~/.agents au démarrage" ;;
    synapse) printf "Synapse : garde-fou sy, capture des sessions (la fiche Synapse rejoint le contexte de démarrage si sy est installé)" ;;
  esac
}
hook_template() { if [ "$1" = codex ]; then echo "$AGENTS_HOME/hooks/codex-hooks.sy.json"; else echo "$AGENTS_HOME/hooks/claude-settings.sy.json"; fi; }
hook_scripts() { # hook_scripts [GROUPE] : scripts cités par les gabarits
  cat "$(hook_template claude)" "$(hook_template codex)" 2>/dev/null | grep -o 'hooks/[A-Za-z0-9._-]*\.sh' | sed 's|^hooks/||' | sort -u |
    while IFS= read -r _s; do [ -z "${1:-}" ] || [ "$(hook_group "$_s")" = "$1" ] && printf '%s\n' "$_s"; done
  return 0
}
sy_present() { sy_bin_path >/dev/null 2>&1; }

hooks_json() { # hooks_json claude|codex : objet JSON des hooks retenus (jq requis)
  _tpl=$(hook_template "$1")
  [ -f "$_tpl" ] || { warn "gabarit de hooks absent : $(tilde "$_tpl")"; printf '{}'; return 0; }
  _keep=""
  for _s in $(hook_scripts); do has_word "$HOOKS" "$(hook_group "$_s")" && _keep="${_keep:+$_keep }$_s"; done
  if has_word "$_keep" sy-guard.sh && ! sy_present; then
    _keep=$(del_word "$_keep" sy-guard.sh)
    [ "$1" = codex ] || warn "sy introuvable : garde-fou sy-guard non branché (il bloquerait tout sans sy). Installe Synapse puis relance brain apply."
  fi
  # Chemins en place, entre apostrophes (dossier avec espaces) ; seules les commandes retenues restent.
  sed "s#~/\\.agents/hooks/\\([A-Za-z0-9._-]*\\.sh\\)#'$AGENTS_HOME/hooks/\\1'#g" "$_tpl" | jq -c --arg keep "$_keep" '
    ($keep | split(" ") | map(select(. != ""))) as $k
    | def kept: (.command // "") as $c | any($k[]; . as $s | $c | contains("/hooks/" + $s + "'"'"'"));
    (.hooks // {})
    | with_entries(.value |= map(.hooks |= map(select(kept)) | select((.hooks | length) > 0)))
    | with_entries(select((.value | length) > 0))'
}

merge_hooks() { # merge_hooks FICHIER JSON_HOOKS
  _f=$1 _ours=$2
  # shellcheck disable=SC2088 # « ~ » littéral voulu : chemin affiché ou motif à reconnaître
  _tilde_home="~/$(printf '%s' "$AGENTS_HOME" | sed "s|^$HOME/||")/hooks/"
  if ! have jq; then
    if [ "$_ours" != "{}" ]; then
      warn "jq absent : fusionne ce bloc à la main dans $(tilde "$_f") puis relance (ou installe jq) :"
      printf '{"hooks":%s}\n' "$_ours"
    fi
    return
  fi
  [ -f "$_f" ] || [ "$_ours" != "{}" ] || return 0
  _src=$_f
  [ -f "$_f" ] || _src=/dev/null
  # shellcheck disable=SC2088 # « ~ » littéral voulu : chemin affiché ou motif à reconnaître
  _new=$( { [ "$_src" = /dev/null ] && echo '{}' || cat "$_src"; } | jq --argjson ours "$_ours" \
    --arg m1 "$AGENTS_HOME/hooks/" --arg m2 "$_tilde_home" --arg m3 "~/.agents/hooks/" '
    def mine: [.hooks[]?.command // ""] | any(contains($m1) or contains($m2) or contains($m3));
    .hooks = ((.hooks // {}) | with_entries(.value |= map(select(mine | not))) | with_entries(select(.value | length > 0)))
    | reduce ($ours | to_entries[]) as $e (.; .hooks[$e.key] = ((.hooks[$e.key] // []) + $e.value))
    | if .hooks == {} then del(.hooks) else . end') || die "$(tilde "$_f") n'est pas un JSON valide"
  if [ -f "$_f" ] && [ "$(jq -S . "$_f")" = "$(printf '%s' "$_new" | jq -S .)" ]; then skip "hooks déjà à jour dans $(tilde "$_f")"; return; fi
  if [ "$DRY" = 1 ]; then say "${D}[dry-run] mettrait à jour $(tilde "$_f")${N}"; return; fi
  mkdir -p "$(dirname "$_f")"
  [ -f "$_f" ] && cp "$_f" "$_f.bak-$STAMP"
  printf '%s\n' "$_new" >"$_f"
  ok "hooks écrits dans $(tilde "$_f")${HOOKS:+ ($HOOKS)}$([ -f "$_f.bak-$STAMP" ] && printf ' — sauvegarde .bak-%s' "$STAMP")"
}

setup_hooks() {
  title "Hooks"
  if [ "$NOHOOKS" = 1 ]; then skip "hooks laissés tels quels (--no-hooks)"; return 0; fi
  if [ -n "$HOOKS" ] && ! have jq; then
    warn "jq absent : hooks non fusionnés. Installe jq puis relance brain apply, ou fusionne à la main les entrées ($HOOKS) de $(tilde "$(hook_template claude)") et $(tilde "$(hook_template codex)")."
    return 0
  fi
  if has_word "$CLIENTS" claude; then merge_hooks "$CLAUDE_HOME/settings.json" "$(hooks_json claude)"; else [ -f "$CLAUDE_HOME/settings.json" ] && merge_hooks "$CLAUDE_HOME/settings.json" '{}'; fi
  if has_word "$CLIENTS" codex; then merge_hooks "$CODEX_DIR/hooks.json" "$(hooks_json codex)"; else [ -f "$CODEX_DIR/hooks.json" ] && merge_hooks "$CODEX_DIR/hooks.json" '{}'; fi
  has_word "$HOOKS" format && ! have ruff && ! have prettier && warn "ni ruff ni prettier : le hook de formatage ne fera rien tant qu'ils manquent"
  return 0
}

next_steps() {
  title "Dépendances et suite"
  has_word "$CLIENTS" claude && ! have claude && say "  - Claude Code : https://claude.com/claude-code"
  has_word "$CLIENTS" codex && ! have codex && say "  - Codex : npm install -g @openai/codex"
  has_word "$CLIENTS" gemini && ! have gemini && say "  - Gemini CLI : npm install -g @google/gemini-cli"
  has_word "$HOOKS" synapse && ! sy_present && say "  - Synapse (sy) : $(tilde "$BRAIN_DIR")/brain install-sy  (ou https://github.com/9Chrk/synapse)"
  { has_word "$SKILLS" web || [ "$SKILLS" = all ]; } && ! have agent-browser && say "  - agent-browser : npm install -g agent-browser && agent-browser install"
  [ "$MCP" = yes ] && ! sy_supports_mcp && ! have npx && say "  - Node.js (npx) pour mcp-obsidian (ou « $(tilde "$BRAIN_DIR")/brain install-sy » pour MCP natif)"
  say "  - Modifier un choix : $(tilde "$BRAIN_DIR")/brain setup   ·   après un git pull à la main : $(tilde "$BRAIN_DIR")/brain apply (le démarrage de session lance brain update seul)"
  if [ -n "$WARNINGS" ]; then printf '\n%sÀ regarder :%s\n%s' "$Y" "$N" "$WARNINGS"; fi
}

summary() {
  title "Récapitulatif"
  say "  Clients     : $CLIENTS"
  say "  Charte      : $CHARTER"
  say "  DA perso    : $DA_MODE ($(tilde "$(da_path)"))"
  say "  Skills      : $SKILLS"
  say "  Hooks       : ${HOOKS:-aucun}"
  if [ "$MEMORY" = none ]; then say "  Mémoire     : aucune"; else
    say "  Mémoire     : $(tilde "$OBSIDIAN_HOME")/$AGENT_VAULT${AGENT_VAULT_GIT:+ (clone de $AGENT_VAULT_GIT)}"
    [ "$MEMORY" = agent+personal ] && say "                $(tilde "$OBSIDIAN_HOME")/$PERSONAL_VAULT${PERSONAL_VAULT_GIT:+ (clone de $PERSONAL_VAULT_GIT)}"
    say "  MCP         : $MCP"
  fi
  [ -n "$EXTRA_VAULTS" ] && say "  Coffres +   : $EXTRA_VAULTS"
  say "  Mise à jour : $AUTO_UPDATE${SYNAPSE_SRC:+ ; Synapse suivi dans $(tilde "$SYNAPSE_SRC")}"
  return 0
}

