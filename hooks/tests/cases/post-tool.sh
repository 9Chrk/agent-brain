# shellcheck shell=sh disable=SC2034
# Cas de test de post-tool-format et post-tool-lint (sourcé par run.sh).
mkdir -p "$REPO/scripts"
printf '#!/bin/sh\nif true; then\necho ok\nfi\n' >"$REPO/scripts/fmt.sh"
FILE=scripts/fmt.sh t "formatage silencieux" post-tool-format post.json 0 -
if command -v shfmt >/dev/null 2>&1; then
  assert "post-tool-format : shfmt indente le fichier" grep -q '^  echo ok' "$REPO/scripts/fmt.sh"
fi
if command -v shellcheck >/dev/null 2>&1; then
  printf '#!/bin/sh\n# Change de dossier.\ncd /tmp/nowhere\nls\n' >"$REPO/scripts/bad.sh"
  FILE=scripts/bad.sh t "erreur shellcheck renvoyée" post-tool-lint post.json 0 "SC2164"
  printf '#!/bin/sh\n# Affiche ok.\necho ok\n' >"$REPO/scripts/good.sh"
  FILE=scripts/good.sh t_not "fichier propre : silence" post-tool-lint post.json "avertissement"
fi
FILE=scripts/absent.sh t "fichier absent : rien" post-tool-lint post.json 0 -
