# shellcheck shell=sh
# Bibliothèque commune des hooks agent-brain (Claude Code et Codex).
# À sourcer : . "$(dirname "$0")/lib/common.sh" puis ab_init <nom-du-hook> "$@".
# Variables exposées : AB_HOOK, AB_CLIENT, AB_PAYLOAD, AB_EVENT, AB_CWD, AB_PROJECT, AB_LIB.

AB_LIB=${AB_LIB:-$(cd "$(dirname "$0")" && pwd)/lib}
AGENTS_HOME=${AGENTS_HOME:-$HOME/.agents}
AB_CONF_GLOBAL=${AB_CONF_GLOBAL:-$(dirname "$AB_LIB")/hooks.conf}
AB_CONF_USER=${AB_CONF_USER:-${XDG_CONFIG_HOME:-$HOME/.config}/agent-brain/hooks.conf}
AB_BRAIN_CONF=${AB_BRAIN_CONF:-$AGENTS_HOME/brain.conf}
AB_STATE=${AB_STATE_DIR:-${XDG_STATE_HOME:-$HOME/.local/state}/agent-brain}
export AB_MODE

# Journaux bornés et compteurs locaux (ab_log, ab_metric).
# shellcheck source=hooks/lib/journal.sh
. "$AB_LIB/journal.sh"

# ab_init : lit les arguments (--client claude|codex) et le JSON d'entrée, puis
# calcule le dossier courant et la racine du projet.
ab_init() {
  AB_HOOK="$1"
  shift
  AB_CLIENT=${AB_CLIENT:-claude}
  AB_MODE=""
  while [ $# -gt 0 ]; do
    case "$1" in
      --client)
        AB_CLIENT="${2:-claude}"
        shift
        [ $# -gt 0 ] && shift
        ;;
      --client=*) AB_CLIENT="${1#--client=}"; shift ;;
      *) AB_MODE="$1"; shift ;;
    esac
  done
  if [ -t 0 ]; then AB_PAYLOAD="{}"; else AB_PAYLOAD=$(cat); fi
  AB_EVENT=$(ab_json .hook_event_name)
  AB_CWD=$(ab_json .cwd)
  [ -n "$AB_CWD" ] && [ -d "$AB_CWD" ] || AB_CWD=$(pwd)
  AB_PROJECT=$(ab_project_root "$AB_CWD")
}

# ab_project_root : racine du dépôt git contenant $1, exprimée avec le même préfixe que
# $1 (chemin logique). Sur macOS, git renvoie le chemin physique (/private/var/…) alors
# que l'agent fournit /var/… : on retire donc le sous-chemin relatif à la racine plutôt
# que d'utiliser --show-toplevel tel quel.
ab_project_root() {
  _apr_prefix=$(git -C "$1" rev-parse --show-prefix 2>/dev/null) || {
    printf '%s' "$1"
    return 0
  }
  _apr_prefix=${_apr_prefix%/}
  if [ -z "$_apr_prefix" ]; then
    printf '%s' "${1%/}"
  else
    printf '%s' "${1%/"$_apr_prefix"}"
  fi
}

# ab_json_engine : choisit le moteur JSON (jq, sinon node, sinon sed approximatif).
ab_json_engine() {
  if [ -n "${AB_JSON_ENGINE:-}" ]; then printf '%s' "$AB_JSON_ENGINE"; return; fi
  if command -v jq >/dev/null 2>&1; then echo jq
  elif command -v node >/dev/null 2>&1; then echo node
  else echo sed; fi
}

# ab_json : extrait un champ du JSON d'entrée (chemin « .a.b », tableaux aplatis
# avec « [] »). Renvoie une chaîne vide si le champ est absent. Usage : ab_json <chemin> [json].
ab_json() {
  _aj_path="$1"
  _aj_doc="${2-$AB_PAYLOAD}"
  case $(ab_json_engine) in
    jq) printf '%s' "$_aj_doc" | jq -r "($_aj_path) // empty | if type == \"string\" then . else tojson end" 2>/dev/null ;;
    node) printf '%s' "$_aj_doc" | node -e '
      let d = ""; process.stdin.on("data", c => d += c).on("end", () => {
        let v; try { v = [JSON.parse(d)]; } catch { return; }
        for (const k of process.argv[1].split(".").filter(Boolean)) {
          v = k.endsWith("[]") ? v.flatMap(o => (o && o[k.slice(0, -2)]) || [])
                               : v.map(o => o == null ? undefined : o[k]).filter(x => x !== undefined);
        }
        for (const x of v) if (x != null) console.log(typeof x === "string" ? x : JSON.stringify(x));
      });' "$_aj_path" 2>/dev/null ;;
    *) ab_json_sed "${_aj_path##*.}" "$_aj_doc" ;;
  esac
}

# ab_json_sed : repli sans jq ni node ; récupère la première valeur (texte, booléen ou
# nombre) de la clé donnée et décode les échappements usuels. Approximatif mais suffisant.
ab_json_sed() {
  _ajs_key=$(printf '%s' "$1" | tr -d '[]')
  _ajs_flat=$(printf '%s' "$2" | tr '\n' ' ')
  _ajs_lit=$(printf '%s' "$_ajs_flat" |
    sed -n -E "s/.*\"$_ajs_key\"[[:space:]]*:[[:space:]]*(true|false|-?[0-9][0-9.]*).*/\\1/p" | head -n 1)
  if [ -n "$_ajs_lit" ]; then
    printf '%s\n' "$_ajs_lit"
    return
  fi
  printf '%s' "$_ajs_flat" |
    sed -n -E "s/.*\"$_ajs_key\"[[:space:]]*:[[:space:]]*\"(([^\"\\\\]|\\\\.)*)\".*/\\1/p" | head -n 1 |
    sed -e 's/\\n/\
/g' -e 's/\\t/	/g' -e 's/\\"/"/g' -e 's/\\\//\//g' -e 's/\\\\/\\/g'
}

# ab_json_str : encode une chaîne en littéral JSON (guillemets compris).
ab_json_str() {
  if [ "$(ab_json_engine)" = jq ]; then
    printf '%s' "$1" | jq -Rs .
  else
    printf '%s' "$1" | awk 'BEGIN { ORS = ""; print "\"" }
      { gsub(/\\/, "\\\\"); gsub(/"/, "\\\""); gsub(/\t/, "\\t"); gsub(/\r/, "");
        if (NR > 1) print "\\n"; print }
      END { print "\"" }'
  fi
}

# ab_conf_read : lit la dernière valeur d'une clé dans un fichier KEY=value (sans l'exécuter).
ab_conf_read() {
  [ -f "$2" ] || return 1
  _acr=$(grep -E "^[[:space:]]*$1[[:space:]]*=" "$2" 2>/dev/null | tail -n 1)
  [ -n "$_acr" ] || return 1
  printf '%s\n' "${_acr#*=}" | sed -e 's/^[[:space:]]*//' -e 's/[[:space:]]*$//' -e 's/^"\(.*\)"$/\1/' -e "s/^'\(.*\)'$/\1/"
}

# ab_conf : valeur d'une clé (projet > utilisateur > global > défaut). Usage : ab_conf <clé> [défaut].
ab_conf() {
  ab_conf_read "$1" "$AB_PROJECT/.agent-brain/hooks.conf" ||
    ab_conf_read "$1" "$AB_CONF_USER" ||
    ab_conf_read "$1" "$AB_CONF_GLOBAL" || printf '%s\n' "${2:-}"
}

# ab_conf_global : valeur d'une clé de sécurité ou d'identité, jamais surchargeable par un projet.
ab_conf_global() {
  ab_conf_read "$1" "$AB_CONF_USER" ||
    ab_conf_read "$1" "$AB_BRAIN_CONF" ||
    ab_conf_read "$1" "$AB_CONF_GLOBAL" || printf '%s\n' "${2:-}"
}

# ab_skipped : vrai si un humain a désactivé ce hook (.agent-brain/skip du projet ou
# ~/.agents/hooks/skip). Chaque utilisation est journalisée avec la raison.
ab_skipped() {
  for _as_file in "$AB_PROJECT/.agent-brain/skip" "$AGENTS_HOME/hooks/skip"; do
    [ -f "$_as_file" ] || continue
    _as_line=$(grep -E "^[[:space:]]*($AB_HOOK|all)([[:space:]:#-]|$)" "$_as_file" 2>/dev/null | head -n 1)
    [ -n "$_as_line" ] || continue
    ab_log "$AB_STATE/skip.log" "$(ab_conf SKIP_LOG_MAX_LINES 500)" \
      "hook=$AB_HOOK client=$AB_CLIENT project=$AB_PROJECT file=$_as_file line=$(printf '%s' "$_as_line" | cut -c1-120)"
    return 0
  done
  return 1
}

# ab_exempt : vrai si le projet est hors cadre (.agent-brain/exempt ou chemin listé
# dans EXEMPT_PATHS). Seuls les gardes de sécurité restent alors actifs.
ab_exempt() {
  [ -f "$AB_PROJECT/.agent-brain/exempt" ] && return 0
  _ae_old_ifs=$IFS
  IFS=:
  for _ae_pat in $(ab_conf_global EXEMPT_PATHS); do
    # shellcheck disable=SC2254
    case "$AB_PROJECT/" in $_ae_pat) IFS=$_ae_old_ifs; return 0 ;; esac
  done
  IFS=$_ae_old_ifs
  return 1
}

# ab_light_mode : vrai si le front matter de docs/plan/phases.md déclare « mode: leger »
# (léger, light) : petit projet, sans DA ni maquettes exigées. La sécurité n'est pas concernée.
ab_light_mode() {
  _alm=$(sed -n -E '1,/^---[[:space:]]*$/{s/^mode:[[:space:]]*([^[:space:]]+).*/\1/p;}' \
    "$AB_PROJECT/docs/plan/phases.md" 2>/dev/null | head -n 1)
  case "$_alm" in leger | léger | light) return 0 ;; esac
  return 1
}

# ab_guard_start : sortie immédiate si le hook est désactivé par un humain ou, pour un
# hook de workflow (« workflow »), si le projet est exempté ou si l'on est un agent enfant.
ab_guard_start() {
  ab_skipped && exit 0
  if [ "${1:-}" = workflow ]; then
    ab_exempt && exit 0
  fi
  return 0
}

# ab_block : bloque l'action (exit 2) avec un message renvoyé à l'agent.
ab_block() {
  printf '⛔ agent-brain/%s : %s\n' "$AB_HOOK" "$1" >&2
  ab_log "$AB_STATE/blocks.log" 500 "hook=$AB_HOOK client=$AB_CLIENT project=$AB_PROJECT"
  ab_metric block
  exit 2
}

# ab_context : injecte un avertissement / contexte non bloquant pour l'agent
# (hookSpecificOutput.additionalContext), avec un message optionnel pour l'humain.
ab_context() {
  _ac_event=${AB_EVENT:-PostToolUse}
  _ac_sys=""
  [ -n "${2:-}" ] && _ac_sys=",\"systemMessage\":$(ab_json_str "$2")"
  printf '{"hookSpecificOutput":{"hookEventName":"%s","additionalContext":%s}%s}\n' \
    "$_ac_event" "$(ab_json_str "$1")" "$_ac_sys"
}

# ab_warn : avertissement standard d'un hook (préfixé), sans bloquer.
ab_warn() {
  ab_metric warn
  ab_context "⚠ agent-brain/$AB_HOOK (avertissement, non bloquant) : $1"
}

# ab_stop_block : empêche l'arrêt (événement Stop) en renvoyant la raison à l'agent.
ab_stop_block() {
  printf '{"decision":"block","reason":%s}\n' "$(ab_json_str "agent-brain/$AB_HOOK : $1")"
}

# ab_key : identifiant court et stable d'une chaîne (pour nommer des fichiers d'état).
ab_key() {
  printf '%s' "$1" | cksum | cut -d ' ' -f 1
}

# ab_timeout : exécute une commande avec une limite de temps si `timeout` existe.
ab_timeout() {
  _at_s="$1"
  shift
  if command -v timeout >/dev/null 2>&1; then timeout "$_at_s" "$@"
  elif command -v gtimeout >/dev/null 2>&1; then gtimeout "$_at_s" "$@"
  else "$@"; fi
}

# ab_in_list : vrai si le mot $1 figure dans la liste séparée par des espaces $2.
ab_in_list() {
  case " $2 " in *" $1 "*) return 0 ;; esac
  return 1
}

# ab_ext : extension (minuscules) d'un chemin, sans le point.
ab_ext() {
  _ax=${1##*/}
  case "$_ax" in *.*) printf '%s' "${_ax##*.}" | tr '[:upper:]' '[:lower:]' ;; esac
}

# ab_abspath : chemin absolu (résolu depuis AB_CWD), sans exiger son existence.
ab_abspath() {
  case "$1" in
    /*) printf '%s' "$1" ;;
    "~"/*) printf '%s' "$HOME/${1#\~/}" ;;
    *) printf '%s' "$AB_CWD/$1" ;;
  esac
}

# ab_tool_files : chemins des fichiers ciblés par l'outil (Write/Edit/Read, ou les
# en-têtes « *** Add/Update/Delete File: » d'un apply_patch Codex), un par ligne.
ab_tool_files() {
  _atf=""
  ab_has_key file_path && _atf=$(ab_json .tool_input.file_path)
  [ -n "$_atf" ] || ! ab_has_key notebook_path || _atf=$(ab_json .tool_input.notebook_path)
  [ -n "$_atf" ] || ! ab_has_key path || _atf=$(ab_json .tool_input.path)
  if [ -n "$_atf" ]; then
    ab_abspath "$_atf"
    echo
    return
  fi
  ab_patch_text | sed -n -E 's/^\*\*\* (Add|Update|Delete) File: (.*)$/\2/p; s/^\*\*\* Move to: (.*)$/\1/p' |
    while IFS= read -r _atf_p; do
      ab_abspath "$_atf_p"
      echo
    done
}

# ab_patch_text : texte d'un patch Codex (apply_patch), quel que soit le champ utilisé.
ab_patch_text() {
  # Pas de marqueur de patch dans la charge utile : aucun appel au moteur JSON (budget < 150 ms).
  case "$AB_PAYLOAD" in *"*** Begin Patch"*) ;; *) return 0 ;; esac
  for _apt_f in .tool_input.command .tool_input.patch .tool_input.input; do
    _apt=$(ab_json "$_apt_f")
    case "$_apt" in *"*** Begin Patch"*) printf '%s\n' "$_apt"; return ;; esac
  done
}

# ab_written_text : contenu écrit par l'outil (Write, Edit, MultiEdit, NotebookEdit,
# lignes ajoutées d'un apply_patch).
ab_written_text() {
  ab_has_key content && ab_json .tool_input.content
  ab_has_key new_string && {
    ab_json .tool_input.new_string
    ab_json '.tool_input.edits[].new_string'
  }
  ab_has_key new_source && ab_json .tool_input.new_source
  ab_patch_text | sed -n 's/^+//p'
}

# ab_has_key CLÉ : vrai si la charge utile contient la clé JSON « "CLÉ" » (filtre rapide,
# sans moteur JSON ; une valeur entre guillemets échappés \"CLÉ\" ne compte pas).
ab_has_key() {
  case "$AB_PAYLOAD" in *"\"$1\""*) return 0 ;; esac
  return 1
}

# ab_command : commande shell de l'outil (Bash / shell Codex), vide sinon.
ab_command() {
  case "$(ab_patch_text)" in ?*) return ;; esac
  _acm=$(ab_json .tool_input.command)
  # Codex peut transmettre la commande sous forme de tableau argv.
  case "$_acm" in '['*) _acm=$(ab_json '.tool_input.command[]' | tr '\n' ' ') ;; esac
  printf '%s' "$_acm"
}

# ab_strip_quotes : retire le contenu des chaînes entre guillemets (pour analyser les
# options d'une commande sans être trompé par un message de commit).
ab_strip_quotes() {
  printf '%s' "$1" | tr '\n' ' ' | sed -E -e "s/'[^']*'/''/g" -e 's/"([^"\\]|\\.)*"/""/g'
}

# ab_find_sy : résout le chemin exécutable du binaire `sy` (SY_BIN, PATH, emplacements
# utilisateur, bundle .app macOS, puis exécutables Windows/WSL). Si SY_BIN est défini,
# ne retombe jamais sur PATH ni les emplacements système.
ab_find_sy() {
  if [ -n "${SY_BIN:-}" ]; then
    if [ -x "$SY_BIN" ] && [ ! -d "$SY_BIN" ]; then
      printf '%s\n' "$SY_BIN"
      return 0
    fi
    _afs_cmd=$(command -v "$SY_BIN" 2>/dev/null)
    if [ -n "$_afs_cmd" ] && [ -x "$_afs_cmd" ] && [ ! -d "$_afs_cmd" ]; then
      printf '%s\n' "$_afs_cmd"
      return 0
    fi
    return 1
  fi
  if command -v sy >/dev/null 2>&1; then
    _afs_cmd=$(command -v sy)
    [ ! -d "$_afs_cmd" ] && printf '%s\n' "$_afs_cmd" && return 0
  fi
  for _afs_c in \
    "$HOME/.local/bin/sy" \
    "$HOME/.cargo/bin/sy" \
    "${SYNAPSE_APP_DIR:+$SYNAPSE_APP_DIR/Contents/MacOS/sy}" \
    "/Applications/Synapse.app/Contents/MacOS/sy" \
    "$HOME/Applications/Synapse.app/Contents/MacOS/sy"; do
    if [ -n "$_afs_c" ] && [ -x "$_afs_c" ] && [ ! -d "$_afs_c" ]; then
      printf '%s\n' "$_afs_c"
      return 0
    fi
  done
  if command -v sy.exe >/dev/null 2>&1; then
    _afs_cmd=$(command -v sy.exe)
    [ ! -d "$_afs_cmd" ] && printf '%s\n' "$_afs_cmd" && return 0
  fi
  for _afs_c in \
    "$HOME/.local/bin/sy.exe" \
    "$HOME/.cargo/bin/sy.exe" \
    "${LOCALAPPDATA:-}/Programs/Synapse/sy.exe" \
    "${LOCALAPPDATA:-}/Synapse/sy.exe"; do
    if [ -n "$_afs_c" ] && [ -x "$_afs_c" ] && [ ! -d "$_afs_c" ]; then
      printf '%s\n' "$_afs_c"
      return 0
    fi
  done
  return 1
}
