# shellcheck shell=sh disable=SC2034
# Cas de test de phase-gate (sourcé par run.sh).
FILE=src/modules/billing/model/invoice.rs TEXT='x' t_not "code moteur : rien" phase-gate write.json "avertissement"
FILE=src/app/Home.tsx TEXT='x' t "front sans phases ni DA" phase-gate write.json 0 "phase moteur.*DA.md.*maquette"
FILE=src/components/button.ts TEXT='x' t "dossier components/" phase-gate write.json 0 "avertissement"
mkdir -p "$REPO/docs/plan" "$REPO/docs/design/maquettes"
printf -- '---\nphase: 4\n---\n# Phases\n' >"$REPO/docs/plan/phases.md"
printf -- '---\nstatus: validée\n---\n# DA\n' >"$REPO/docs/design/DA.md"
FILE=src/app/Home.tsx TEXT=x t "maquettes manquantes" phase-gate write.json 0 "maquette"
: >"$REPO/docs/design/maquettes/accueil.png"
FILE=src/app/Home.tsx TEXT='x' t_not "tout est prêt : silence" phase-gate write.json "avertissement"
printf -- '---\nphase: 1\n---\n' >"$REPO/docs/plan/phases.md"
FILE=src/app/Home.tsx TEXT='x' t "phase 1 : moteur pas fini" phase-gate edit.json 0 "phase moteur"
FILE=src/ui/x.vue TEXT='x' t "Codex apply_patch" phase-gate codex-patch.json 0 "additionalContext" --client codex
mkdir -p "$REPO/.agent-brain" && : >"$REPO/.agent-brain/exempt"
FILE=src/app/Home.tsx TEXT='x' t_not "projet exempté" phase-gate write.json "avertissement"
