# shellcheck shell=sh disable=SC2034
# Cas de test de readme-drift (sourcé par run.sh).
mkdir -p "$REPO/src" "$REPO/skills/a" "$REPO/skills/b"
: >"$REPO/src/main.rs"
: >"$REPO/skills/a/SKILL.md"
: >"$REPO/skills/b/SKILL.md"
mkdir -p "$REPO/.github/workflows" && : >"$REPO/.github/workflows/ci.yml"
printf '# Projet\n\nContient 2 skills.\n\n## Structure du dépôt\n\n```text\nprojet/\n├── .github/workflows/   # CI\n├── src/   # code\n├── skills/\n│   └── a/\n└── README.md\n```\n\n## Licence\n' >"$REPO/README.md"
t_not "README à jour" readme-drift stop.json "decision"
mkdir -p "$REPO/skills/c" && : >"$REPO/skills/c/SKILL.md"
mkdir -p "$REPO/docs" && : >"$REPO/docs/x.md"
t "dossier non listé et compteur faux" readme-drift stop.json 0 'docs/.*annonce 2 skills, il y en a 3'
t_not "signalé une seule fois" readme-drift stop.json "decision"
rm -rf "$REPO/src"
t "entrée listée mais absente" readme-drift stop.json 0 "« src » est listé"
t_not "relance en cours : silence" readme-drift stop-active.json "decision"
