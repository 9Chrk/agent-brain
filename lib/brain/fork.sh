# shellcheck shell=sh disable=SC2034
# Écrans conditionnels d'appropriation d'un fork (personnalisation de brain.conf).
# Module de brain : sourcé par le script brain, pas exécuté seul.

init_fork_state() {
  FORK_NEEDED=0
  FORK_GH_USER=""
  FORK_AUTHOR=""
  FORK_PREFIX=""
  FORK_EXEMPT=""
  FORK_COMMIT="no"
  is_fork_unconfigured || return 0
  FORK_NEEDED=1
  FORK_GH_USER=$(origin_github_user)
  if [ -z "$FORK_GH_USER" ]; then
    _ifs_gh=$(read_conf_val "$BRAIN_CONF" GITHUB_USER "")
    [ "$_ifs_gh" != "9Chrk" ] && FORK_GH_USER="$_ifs_gh"
  fi
  FORK_AUTHOR=$(git -C "$AGENTS_HOME" config user.name 2>/dev/null || git config user.name 2>/dev/null || true)
  if [ -z "$FORK_AUTHOR" ]; then
    _ifs_au=$(read_conf_val "$BRAIN_CONF" AUTHOR_NAME "")
    [ "$_ifs_au" != "Jawad" ] && FORK_AUTHOR="$_ifs_au"
  fi
  if [ -n "$FORK_GH_USER" ] && [ "$FORK_GH_USER" != "9Chrk" ]; then
    FORK_PREFIX="$(printf '%s' "$FORK_GH_USER" | tr '[:upper:]' '[:lower:]')-"
  fi
}

fork_screen() {
  [ "$FORK_NEEDED" = 1 ] || { SHOWN=0; return 0; }
  STEP=0
  case "$1" in
    1) ask_text FORK_GH_USER "0/7 · Fork détecté — identifiant GitHub (brain.conf)" "$FORK_GH_USER" ;;
    2) ask_text FORK_AUTHOR "   Nom d'auteur dans tes gabarits / skills" "$FORK_AUTHOR" ;;
    3) ask_text FORK_PREFIX "   Préfixe de tes nouvelles skills maison (« - » pour garder 9chrk-)" "$FORK_PREFIX" ;;
    4) ask_text FORK_EXEMPT "   Chemins de projets exemptés du workflow (ex. */cours/*:*/tp-* ; « - » pour aucun)" "$FORK_EXEMPT" ;;
    5) choose_one FORK_COMMIT "   Créer un commit local pour brain.conf sur cette branche ?" "$FORK_COMMIT" \
         "no|Non : je commiterai plus tard" \
         "yes|Oui : commit chore sur brain.conf pour le synchroniser" ;;
    *) SHOWN=0 ;;
  esac
  return 0
}

apply_fork_conf() {
  [ "$FORK_NEEDED" = 1 ] || return 0
  write_brain_conf "$FORK_GH_USER" "$FORK_AUTHOR" "$FORK_PREFIX" "$FORK_EXEMPT"
  if [ -n "$FORK_GH_USER" ] && { [ -z "$GITHUB_USER" ] || [ "$GITHUB_USER" = "9Chrk" ]; }; then
    GITHUB_USER="$FORK_GH_USER"
  fi
  if [ "$FORK_COMMIT" = yes ] && [ "$DRY" != 1 ] && git -C "$AGENTS_HOME" rev-parse --git-dir >/dev/null 2>&1; then
    if ! git -C "$AGENTS_HOME" diff --quiet -- brain.conf; then
      git -C "$AGENTS_HOME" add brain.conf &&
        git -C "$AGENTS_HOME" commit -q -m "chore: personnalise brain.conf pour ${FORK_GH_USER:-fork}" &&
        ok "brain.conf commité localement sur $(git -C "$AGENTS_HOME" symbolic-ref --short HEAD 2>/dev/null || echo HEAD)"
    fi
  fi
}
