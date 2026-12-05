#!/bin/sh
# Point d'entrée unique des vérifications locales : lance chaque scripts/check-*.sh.
# C'est cette commande qui fait foi (la CI ne fait que la rejouer).
set -eu
here=$(dirname "$0")
status=0
for f in "$here"/check-*.sh; do
  [ -e "$f" ] || continue
  # Le script Tauri appelle lui-même rust et ts-react : on évite le doublon.
  if [ -e "$here/check-tauri.sh" ] && [ "$f" != "$here/check-tauri.sh" ]; then continue; fi
  echo "== $(basename "$f")"
  sh "$f" || status=1
done
[ "$status" -eq 0 ] && echo "✓ vérification complète verte" || echo "✗ vérification en échec" >&2
exit "$status"
