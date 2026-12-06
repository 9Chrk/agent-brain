#!/bin/sh
# Hook PreToolUse (Read/Write/Edit/MultiEdit/NotebookEdit/Bash/apply_patch) — BLOQUANT.
# Empêche d'écrire un secret (clé privée, token connu) dans un fichier ou une commande.
# Les chemins sensibles (.env, clés) et les commandes destructives sont du ressort de
# `sy guard` (sy-guard.sh) : on ne les vérifie ici que si le binaire sy est absent.
. "$(dirname "$0")/lib/common.sh"
. "$AB_LIB/secrets.sh"
ab_init secret-guard "$@"
ab_guard_start security

# sy_available : vrai si `sy guard` est disponible (il couvre déjà les chemins sensibles).
sy_available() {
  if [ -n "${SY_BIN:-}" ]; then
    command -v "$SY_BIN" >/dev/null 2>&1
    return
  fi
  command -v sy >/dev/null 2>&1 || [ -x "$HOME/.local/bin/sy" ] || [ -x "$HOME/.cargo/bin/sy" ]
}

# check_content : bloque si le contenu écrit ou la commande contient un secret connu.
check_content() {
  _cc_kind=$({
    ab_written_text
    ab_command
  } | ab_find_secret) || return 0
  ab_block "$_cc_kind détecté dans le contenu ou la commande. Ne l'écris jamais en clair : lis-le depuis une variable d'environnement ou un gestionnaire de secrets, et mets un exemple factice dans .env.example."
}

# check_generic : avertit (sans bloquer) sur une affectation littérale qui ressemble à un secret.
check_generic() {
  if ab_written_text | ab_generic_secret; then
    ab_warn "une valeur ressemble à un mot de passe ou une clé écrite en dur. Si c'est un vrai secret, remplace-le par une variable d'environnement."
  fi
}

# check_paths : repli quand sy est absent — fichiers sensibles lus ou écrits.
check_paths() {
  ab_tool_files | while IFS= read -r _cp_f; do
    [ -n "$_cp_f" ] && ab_sensitive_path "$_cp_f" && printf '%s\n' "$_cp_f"
  done | head -n 1
}

# check_command_paths : repli quand sy est absent — commande qui lit ou affiche un secret.
check_command_paths() {
  # Le echo final ajoute le retour à la ligne sans lequel read ignorerait le dernier mot.
  {
    ab_command
    echo
  } | tr ' \t;&|<>"'"'"'' '\n' | while IFS= read -r _ccp_w; do
    [ -n "$_ccp_w" ] && ab_sensitive_path "$_ccp_w" && printf '%s\n' "$_ccp_w"
  done | head -n 1
}

check_content
if ! sy_available; then
  _sg_hit=$(check_paths)
  [ -n "$_sg_hit" ] || _sg_hit=$(check_command_paths)
  [ -z "$_sg_hit" ] ||
    ab_block "accès à un fichier sensible ($(basename "$_sg_hit")) refusé. Utilise .env.example pour la structure, et demande à l'utilisateur la valeur s'il le faut."
fi
check_generic
exit 0
