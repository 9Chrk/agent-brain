#!/bin/sh
# Hook PostToolUse (fichiers front) — AVERTISSEMENT. Repère les valeurs de design écrites
# en dur hors des fichiers de tokens : couleurs hex/rgb/hsl, valeurs Tailwind arbitraires
# (bg-[#…], w-[37px]) et px « magiques ». Elles doivent passer par les tokens de la DA.
. "$(dirname "$0")/lib/common.sh"
ab_init token-guard "$@"
ab_guard_start workflow

# is_token_file : vrai si le fichier définit les tokens (valeurs en dur légitimes).
is_token_file() {
  for _tf in $(ab_conf TOKEN_FILES 'tokens theme tailwind.config'); do
    case "${1##*/}" in *"$_tf"*) return 0 ;; esac
  done
  return 1
}

# scan : affiche « ligne : extrait » pour chaque valeur en dur du fichier (max 8).
# Les déclarations de variables CSS (--x: …) et les commentaires sont des définitions, ignorées.
scan() {
  awk -v allowed=" $(ab_conf TOKEN_PX_ALLOWED '0px 1px 2px') " -v name="${1#"$AB_PROJECT"/}" '
    # has_hex : vrai si la ligne contient une couleur #rgb, #rgba, #rrggbb ou #rrggbbaa.
    function has_hex(s,   r, len, nx) {
      while (match(s, /#[0-9a-fA-F]+/)) {
        len = RLENGTH - 1; nx = substr(s, RSTART + RLENGTH, 1); r = substr(s, RSTART + RLENGTH)
        if ((len == 3 || len == 4 || len == 6 || len == 8) && nx !~ /[A-Za-z0-9_-]/) return 1
        s = r
      }
      return 0
    }
    { line = $0; sub(/^[ \t]+/, "", line) }
    line ~ /^(--[A-Za-z0-9-]+[ \t]*:|\/\/|\/\*|\*|<!--)/ { next }
    {
      bad = has_hex(line) || (line ~ /(rgb|rgba|hsl|hsla)\([ \t]*[0-9]/) || (line ~ /-\[[^]]+\]/)
      rest = " " line
      while (!bad && match(rest, /[^0-9.a-zA-Z_-][0-9]+(\.[0-9]+)?px/)) {
        v = substr(rest, RSTART + 1, RLENGTH - 1)
        if (index(allowed, " " v " ") == 0) bad = 1
        rest = substr(rest, RSTART + RLENGTH)
      }
      if (bad && n++ < 8) print "- " name ":" NR ": " substr(line, 1, 100)
    }' "$1" 2>/dev/null
}

ISSUES=$(ab_tool_files | while IFS= read -r f; do
  [ -f "$f" ] || continue
  ab_in_list "$(ab_ext "$f")" "$(ab_conf FRONT_EXTENSIONS 'tsx jsx vue svelte css')" || continue
  is_token_file "$f" || scan "$f"
done)
[ -n "$ISSUES" ] || exit 0
ab_warn "valeurs de design en dur (couleurs, px, Tailwind arbitraire) :
$ISSUES
Utilise les tokens de la DA (variables CSS, thème Tailwind, tokens.json). Si une valeur manque, ajoute-la aux tokens plutôt que dans le composant."
exit 0
