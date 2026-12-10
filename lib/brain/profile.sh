# shellcheck shell=sh disable=SC2034,SC2119,SC2120
# Profil de la machine, packs de skills et fragments de charte proposés.
# Module de brain : sourcé par le script brain, pas exécuté seul. Les variables et fonctions
# sont partagées entre modules, d'où les avertissements SC2034 / SC2119 / SC2120 désactivés.

# ───────────────────────────── profil ─────────────────────────────
detect_clients() {
  _c=""
  { have claude || [ -d "$CLAUDE_HOME" ]; } && _c="claude"
  { have codex || [ -d "$CODEX_DIR" ]; } && _c=$(add_word "$_c" codex)
  { have gemini || [ -d "$GEMINI_HOME" ]; } && _c=$(add_word "$_c" gemini)
  printf '%s' "${_c:-claude}"
}

read_conf_val() { # read_conf_val FICHIER CLE [DEFAUT] : lit KEY=value sans exécuter le fichier
  [ -f "$1" ] || { printf '%s' "${3:-}"; return 0; }
  _rcv=$(grep -E "^[[:space:]]*$2[[:space:]]*=" "$1" 2>/dev/null | tail -n 1 || true)
  [ -n "$_rcv" ] || { printf '%s' "${3:-}"; return 0; }
  printf '%s' "${_rcv#*=}" | sed -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//' -e 's/^"\(.*\)"$/\1/' -e "s/^'\(.*\)'$/\1/"
}

origin_github_user() {
  _ogu_url=$(git -C "$AGENTS_HOME" remote get-url origin 2>/dev/null || true)
  case "$_ogu_url" in
    *github.com[/:]*)
      printf '%s\n' "$_ogu_url" | sed -n -E 's#.*github\.com[/:]([^/:]+)/.*#\1#p' | head -n 1
      ;;
  esac
}

is_fork_unconfigured() {
  _ifu_match=0
  if [ "${BRAIN_FORCE_FORK_SCREEN:-0}" = 1 ]; then
    _ifu_match=1
  else
    _ifu_url=$(git -C "$AGENTS_HOME" remote get-url origin 2>/dev/null || true)
    if [ -n "$_ifu_url" ]; then
      case "$_ifu_url" in
        *9Chrk/agent-brain*) ;;
        *) _ifu_match=1 ;;
      esac
    fi
  fi
  [ "$_ifu_match" = 1 ] || return 1
  _ifu_gh=$(read_conf_val "$BRAIN_CONF" GITHUB_USER "")
  _ifu_au=$(read_conf_val "$BRAIN_CONF" AUTHOR_NAME "")
  [ "$_ifu_gh" = "9Chrk" ] || [ "$_ifu_au" = "Jawad" ]
}

defaults() {
  CLIENTS=$(detect_clients)
  CHARTER="core"
  DA_MODE="repo"
  GITHUB_USER=$(read_conf_val "$BRAIN_CONF" GITHUB_USER "")
  SKILLS="method quality git"
  HOOKS="format"
  MEMORY="none"
  OBSIDIAN_HOME="$HOME/Obsidian"
  AGENT_VAULT="AgentVault" AGENT_VAULT_GIT=""
  PERSONAL_VAULT="PersonalVault" PERSONAL_VAULT_GIT=""
  EXTRA_VAULTS=""
  MCP="no"
  AUTO_UPDATE="all"
  SYNAPSE_SRC=""
  SYNAPSE_CHANNEL="auto"
  PRESET=""
}

load_profile() {
  defaults
  [ -f "$PROFILE" ] || return 1
  # shellcheck disable=SC1090
  . "$PROFILE"
  return 0
}

q() { printf "'%s'" "$(printf '%s' "$1" | sed "s/'/'\\\\''/g")"; }

save_profile() {
  _dir=$(dirname "$PROFILE")
  if [ "$DRY" = 1 ]; then say "${D}[dry-run] écrirait $PROFILE${N}"; return; fi
  mkdir -p "$_dir"
  cat >"$PROFILE" <<EOF
# Profil agent-brain : généré par \`brain setup\` le $(date '+%Y-%m-%d %H:%M').
# Modifiable à la main, puis \`brain apply\`. Les listes sont séparées par des espaces.
CLIENTS=$(q "$CLIENTS")                 # claude codex gemini cursor agents
CHARTER=$(q "$CHARTER")                 # core conventions routing browser (obsidian, personal, synapse, guards : déduits)
DA_MODE=$(q "$DA_MODE")                 # repo | local-starter | local-blank
GITHUB_USER=$(q "$GITHUB_USER")         # identifiant GitHub utilisé dans les gabarits (vide = valeur de brain.conf)
SKILLS=$(q "$SKILLS")                   # all, none, ou des packs : $(pack_ids | tr '\n' ' ')
HOOKS=$(q "$HOOKS")                     # format guards synapse
MEMORY=$(q "$MEMORY")                   # none | agent | agent+personal
OBSIDIAN_HOME=$(q "$(tilde "$OBSIDIAN_HOME")")
AGENT_VAULT=$(q "$AGENT_VAULT")
AGENT_VAULT_GIT=$(q "$AGENT_VAULT_GIT")       # URL git d'un coffre existant à cloner (vide = coffre neuf)
PERSONAL_VAULT=$(q "$PERSONAL_VAULT")
PERSONAL_VAULT_GIT=$(q "$PERSONAL_VAULT_GIT")
EXTRA_VAULTS=$(q "$EXTRA_VAULTS")       # coffres vides supplémentaires
MCP=$(q "$MCP")                         # yes : branche les coffres aux agents via mcp-obsidian
AUTO_UPDATE=$(q "$AUTO_UPDATE")         # all : au démarrage d'une session, pull + apply complet · charter : sans les hooks · off
SYNAPSE_SRC=$(q "$(tilde "$SYNAPSE_SRC")")  # clone Synapse à tenir à jour (pull + recompilation de sy) ; vide = non suivi
PRESET=$(q "$PRESET")                   # préréglage de départ (profiles/<nom>.conf), indicatif
SYNAPSE_CHANNEL=$(q "$SYNAPSE_CHANNEL") # auto : .app ou binaire release (ou source si SYNAPSE_SRC défini) · release · source · off
EOF
  ok "profil écrit : $(tilde "$PROFILE")"
}

# Rend le profil cohérent : dépendances entre modules.
normalize() {
  OBSIDIAN_HOME=$(expand_path "$OBSIDIAN_HOME")
  CHARTER=$(add_word "$CHARTER" core)
  _c=""
  for _m in $CHARTER; do case "$_m" in obsidian | personal | synapse | guards) ;; *) _c=$(add_word "$_c" "$_m") ;; esac; done
  CHARTER=$_c
  case "$MEMORY" in
    agent) CHARTER=$(add_word "$CHARTER" obsidian) ;;
    agent+personal) CHARTER=$(add_word "$(add_word "$CHARTER" obsidian)" personal) ;;
    none) MCP="no" ;;
    *) die "MEMORY inconnu : $MEMORY (none, agent ou agent+personal)" ;;
  esac
  case "$DA_MODE" in repo | local-starter | local-blank) ;; *) die "DA_MODE inconnu : $DA_MODE (repo, local-starter ou local-blank)" ;; esac
  case "$AUTO_UPDATE" in all | charter | off) ;; *) die "AUTO_UPDATE inconnu : $AUTO_UPDATE (all, charter ou off)" ;; esac
  case "$SYNAPSE_CHANNEL" in auto | release | source | off) ;; *) die "SYNAPSE_CHANNEL inconnu : $SYNAPSE_CHANNEL (auto, release, source ou off)" ;; esac
  [ "$SYNAPSE_SRC" != "-" ] || SYNAPSE_SRC=""
  if has_word "$HOOKS" synapse; then
    [ "$MEMORY" != none ] || die "le module synapse demande un coffre (MEMORY=agent ou agent+personal)"
    CHARTER=$(add_word "$CHARTER" synapse)
  fi
  has_word "$HOOKS" guards && CHARTER=$(add_word "$CHARTER" guards)
  if has_word "$CHARTER" browser && [ "$SKILLS" != all ] && ! has_word "$SKILLS" web; then
    SKILLS=$(add_word "$(printf '%s' "$SKILLS" | sed 's/^none$//')" web)
    say "${D}ℹ module navigateur : pack de skills « web » ajouté${N}"
  fi
  for _cl in $CLIENTS; do case "$_cl" in claude | codex | gemini | cursor | agents) ;; *) die "client inconnu : $_cl (claude, codex, gemini, cursor ou agents)" ;; esac; done
  [ -n "$CLIENTS" ] || die "aucun client choisi (claude, codex, gemini, cursor ou agents)"
}

# ───────────────────────────── packs de skills ─────────────────────────────
# Skills : tout dossier skills/<nom>/SKILL.md est découvert. Celles qui ne sont dans aucun pack de
# modules/skill-packs.txt tombent dans le pack automatique « other » : une skill ajoutée demain
# apparaît dans le questionnaire sans toucher au script.
all_skills() { for _d in "$AGENTS_HOME"/skills/*/; do [ -f "$_d/SKILL.md" ] && basename "$_d"; done; return 0; }
packed_skills() { grep -v '^#' "$PACKS_FILE" | grep -v '^$' | cut -d'|' -f3 | tr ' ' '\n' | grep -v '^$' || true; }
unpacked_skills() {
  _p=$(packed_skills)
  if [ -z "$_p" ]; then all_skills; else all_skills | grep -vxF "$_p" || true; fi
}
pack_lines() { # id|libellé|skills, packs du fichier puis « other » s'il reste des skills non classées
  # Seules les skills réellement présentes dans skills/ sont gardées ; un pack vidé est masqué.
  _all=" $(all_skills | tr '\n' ' ') "
  grep -v '^#' "$PACKS_FILE" | grep -v '^$' | while IFS='|' read -r _id _lb _sk; do
    _k=""
    IFS=' ' # l'appelant peut avoir IFS=retour à la ligne (écran 5)
    for _s in $_sk; do case "$_all" in *" $_s "*) _k="${_k:+$_k }$_s" ;; esac; done
    [ -z "$_k" ] || printf '%s|%s|%s\n' "$_id" "$_lb" "$_k"
  done
  _u=$(unpacked_skills | tr '\n' ' ' | sed 's/ $//')
  [ -z "$_u" ] || printf 'other|Autres skills (non classées dans un pack)|%s\n' "$_u"
}
pack_ids() { pack_lines | cut -d'|' -f1; }
pack_options() { pack_lines | while IFS='|' read -r _id _lb _sk; do printf '%s|%s (%s)|%s\n' "$_id" "$_lb" "$(printf '%s' "$_sk" | wc -w | tr -d ' ')" "$_sk"; done; }
pack_skills() { pack_lines | grep "^$1|" | cut -d'|' -f3; }

# Charte : chaque charter/NN-<id>.md est un module. Sa première ligne peut porter un marqueur :
#   <!-- brain:core -->            toujours inclus
#   <!-- brain:auto -->            ajouté par brain selon les autres choix (mémoire, Synapse)
#   <!-- brain:option Libellé -->  proposé à l'étape 2 avec ce libellé
# Sans marqueur, le fragment est proposé à l'étape 2 sous son premier titre « ## ».
# shellcheck disable=SC2012 # noms maîtrisés NN-id.md, tri voulu
charter_files() { ls "$AGENTS_HOME"/charter/[0-9][0-9]-*.md 2>/dev/null | sort; }
charter_id() { _b=$(basename "$1" .md); printf '%s' "${_b#[0-9][0-9]-}"; }
charter_kind() {
  [ "$(charter_id "$1")" = header ] && { printf header; return 0; }
  _m=$(sed -n '1s/^<!-- brain:\([a-z]*\).*-->$/\1/p' "$1")
  printf '%s' "${_m:-option}"
}
charter_heading() { sed -n 's/^## //p' "$1" | head -n 1; }
charter_label() {
  _l=$(sed -n '1s/^<!-- brain:[a-z]* \(.*\) -->$/\1/p' "$1")
  printf '%s' "${_l:-$(charter_heading "$1")}"
}
charter_options() { # id|libellé|aperçu de la première règle
  charter_files | while IFS= read -r _f; do
    [ "$(charter_kind "$_f")" = option ] || continue
    printf '%s|%s|%s\n' "$(charter_id "$_f")" "$(charter_label "$_f")" \
      "$(sed -n 's/^- //p' "$_f" | head -n 1 | sed 's/\*\*//g' | cut -c1-110)"
  done
}
charter_option_ids() { charter_options | cut -d'|' -f1; }

selected_skills() {
  case "$SKILLS" in
    all) for _d in "$AGENTS_HOME"/skills/*/; do [ -f "$_d/SKILL.md" ] && basename "$_d"; done ;;
    none | "") ;;
    *) for _p in $SKILLS; do
      _s=$(pack_skills "$_p")
      [ -n "$_s" ] || { warn "pack de skills inconnu : $_p"; continue; }
      for _k in $_s; do printf '%s\n' "$_k"; done
    done ;;
  esac
}

