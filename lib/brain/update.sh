# shellcheck shell=sh disable=SC2034,SC2119,SC2120
# Mise à jour automatique : agent-brain (pull + apply) et, si configuré, Synapse (pull + build).
# Module de brain : sourcé par le script brain, pas exécuté seul. Les variables et fonctions
# sont partagées entre modules, d'où les avertissements SC2034 / SC2119 / SC2120 désactivés.

# ───────────────────────────── mise à jour ─────────────────────────────
UP_STATE="${AB_STATE_DIR:-${XDG_STATE_HOME:-$HOME/.local/state}/agent-brain}"
UP_LOG="$UP_STATE/update.log"
UP_NOTE="$UP_STATE/update-note"

# up_log MESSAGE : ajoute une ligne datée au journal (200 dernières lignes gardées).
up_log() {
  printf '%s %s\n' "$(date '+%Y-%m-%d %H:%M')" "$*" >>"$UP_LOG"
  tail -n 200 "$UP_LOG" >"$UP_LOG.tmp" 2>/dev/null && mv -f "$UP_LOG.tmp" "$UP_LOG"
  say "$*"
}

# up_note MESSAGE : journalise et garde le message pour le contexte de la prochaine session.
up_note() {
  up_log "$*"
  printf -- '- %s\n' "$*" >>"$UP_NOTE"
}

# up_lock : un seul `brain update` à la fois ; un verrou de plus d'une heure est périmé.
up_lock() {
  find "$UP_STATE/update.lock" -maxdepth 0 -mmin +60 -exec rmdir {} \; 2>/dev/null
  mkdir "$UP_STATE/update.lock" 2>/dev/null || return 1
  trap 'rmdir "$UP_STATE/update.lock" 2>/dev/null' EXIT
}

# repo_ready DOSSIER : vrai si c'est un clone git sur main (ou master) sans modification suivie.
repo_ready() {
  _rr=$(git -C "$1" symbolic-ref --short HEAD 2>/dev/null) || return 1
  case "$_rr" in main | master) ;; *) return 1 ;; esac
  [ -z "$(git -C "$1" status --porcelain --untracked-files=no 2>/dev/null)" ]
}

# ff_pull DOSSIER : avance rapide depuis origin, sans jamais demander d'identifiants.
# Affiche le nombre de commits arrivés ; code 1 si le pull échoue.
ff_pull() {
  _fp=$(git -C "$1" rev-parse HEAD 2>/dev/null) || return 1
  GIT_TERMINAL_PROMPT=0 git -C "$1" pull --ff-only --quiet >/dev/null 2>&1 || return 1
  git -C "$1" rev-list --count "$_fp..HEAD"
}

# update_brain : met ~/.agents à jour puis réapplique le profil (hooks compris si AUTO_UPDATE=all).
update_brain() {
  if ! repo_ready "$AGENTS_HOME"; then
    up_log "agent-brain : clone modifié ou hors de main, mise à jour sautée"
    return 0
  fi
  ff_pull "$AGENTS_HOME" >/dev/null || up_log "agent-brain : git pull impossible (réseau ?)"
  # On réapplique dès que le commit en place n'est pas celui du dernier apply réussi : cela couvre
  # aussi un pull fait ailleurs (à la main, ou par une ancienne version du hook).
  _ub_head=$(git -C "$AGENTS_HOME" rev-parse HEAD)
  [ "$_ub_head" != "$(cat "$UP_STATE/brain-applied" 2>/dev/null)" ] || return 0
  _ub_sha=$(git -C "$AGENTS_HOME" log -1 --format=%h)
  _ub_args=""
  [ "$AUTO_UPDATE" = charter ] && _ub_args="--no-hooks"
  # Le nouveau code est relancé dans un processus neuf : ce shell a sourcé l'ancien.
  # shellcheck disable=SC2086 # option vide ou unique, découpage voulu
  if sh "$AGENTS_HOME/brain" apply $_ub_args --profile "$PROFILE" >>"$UP_LOG" 2>&1; then
    up_note "agent-brain à jour ($_ub_sha) et réappliqué${_ub_args:+ sans les hooks}"
  else
    up_note "agent-brain : brain apply a échoué sur $_ub_sha ; voir $(tilde "$UP_LOG")"
  fi
}

# sy_destination : binaire sy à remplacer (celui du PATH, sinon ~/.local/bin/sy).
sy_destination() {
  _sd=$(command -v sy 2>/dev/null) || _sd="$HOME/.local/bin/sy"
  printf '%s' "$_sd"
}

# update_synapse : met à jour le clone Synapse et recompile sy si son code a changé.
update_synapse() {
  [ -n "$SYNAPSE_SRC" ] || return 0
  _us=$(expand_path "$SYNAPSE_SRC")
  repo_ready "$_us" || { up_log "Synapse : $(tilde "$_us") modifié ou hors de main, mise à jour sautée"; return 0; }
  ff_pull "$_us" >/dev/null || { up_log "Synapse : git pull impossible (réseau ?)"; return 0; }
  _us_head=$(git -C "$_us" rev-parse HEAD)
  [ "$_us_head" != "$(cat "$UP_STATE/synapse-built" 2>/dev/null)" ] || return 0
  _us_cargo=$(command -v cargo 2>/dev/null) || _us_cargo="$HOME/.cargo/bin/cargo"
  [ -x "$_us_cargo" ] || { up_note "Synapse : cargo introuvable, sy n'a pas été recompilé"; return 0; }
  _us_dest=$(sy_destination)
  if (cd "$_us" && nice "$_us_cargo" build --release --locked -p sy-cli) >>"$UP_LOG" 2>&1 &&
    mkdir -p "$(dirname "$_us_dest")" && cp "$_us/target/release/sy" "$_us_dest.new" && mv -f "$_us_dest.new" "$_us_dest"; then
    printf '%s\n' "$_us_head" >"$UP_STATE/synapse-built"
    up_note "Synapse recompilé ($(git -C "$_us" log -1 --format=%h)) et installé dans $(tilde "$_us_dest")"
  else
    rm -f "$_us_dest.new"
    up_note "Synapse : la compilation de sy a échoué ; voir $(tilde "$UP_LOG")"
  fi
}

# cmd_update : brain update, lancé en arrière-plan par le hook de démarrage de session.
cmd_update() {
  load_profile || { say "Pas de profil ($(tilde "$PROFILE")) : lance d'abord brain setup."; return 0; }
  [ "$AUTO_UPDATE" != off ] || { say "Mise à jour automatique désactivée (AUTO_UPDATE=off)."; return 0; }
  mkdir -p "$UP_STATE"
  up_lock || { say "Une mise à jour est déjà en cours."; return 0; }
  update_brain
  update_synapse
}

# record_applied : note le commit appliqué par brain apply, pour que brain update ne le
# réapplique pas. Un apply partiel (--no-hooks) ne compte que si c'est le mode choisi.
record_applied() {
  [ "$DRY" = 0 ] || return 0
  [ "$NOHOOKS" = 0 ] || [ "$AUTO_UPDATE" = charter ] || return 0
  _ra=$(git -C "$AGENTS_HOME" rev-parse HEAD 2>/dev/null) || return 0
  mkdir -p "$UP_STATE" && printf '%s\n' "$_ra" >"$UP_STATE/brain-applied"
}

# update_status : section « Mise à jour automatique » de brain status.
update_status() {
  title "Mise à jour automatique"
  say "  mode : $AUTO_UPDATE (all : charte, skills et hooks · charter : sans les hooks · off)"
  say "  Synapse : ${SYNAPSE_SRC:-non suivi (SYNAPSE_SRC vide)}"
  if [ -s "$UP_LOG" ]; then say "  dernier événement : $(tail -n 1 "$UP_LOG")"; else say "  aucun événement journalisé"; fi
}
