# shellcheck shell=sh disable=SC2034
# Cas de test de arch-guard (sourcé par run.sh).
FILE=src/utils/helpers.ts t_not "pas de src/modules : inactif" arch-guard post.json "avertissement"
mkdir -p "$REPO/src/modules/billing/model"
FILE=src/modules/billing/model/invoice.ts t_not "fichier bien rangé" arch-guard post.json "avertissement"
FILE=src/modules/billing/index.ts t_not "index du module" arch-guard post.json "avertissement"
FILE=src/main.rs t_not "point d'entrée admis" arch-guard post.json "avertissement"
FILE=src/utils/helpers.ts t "dossier hors arborescence" arch-guard post.json 0 "utils.*hors arborescence"
FILE=src/helpers.ts t "fichier à la racine de src" arch-guard post.json 0 "racine de src"
FILE=src/modules/billing/stuff/x.ts t "couche inconnue" arch-guard post.json 0 "couche « stuff »"
FILE=src/modules/billing/pricing.ts t "fichier libre à la racine du module" arch-guard post.json 0 "racine du module"
FILE=src/misc/a.rs t "Codex apply_patch" arch-guard codex-post-patch.json 0 "hors arborescence" --client codex
