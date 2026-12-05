# shellcheck shell=sh disable=SC2034
# Cas de test de done-gate (sourcé par run.sh).
TEXT='ajoute une fonction' t "ligne de base" done-gate prompt.json 0 - --baseline
t "rien n'a changé" done-gate stop.json 0 -
printf 'fn main() {}\n' >"$REPO/main.rs"
t "pas de commande de check : signalé" done-gate stop.json 0 "aucune commande"
t_not "signalé une seule fois" done-gate stop.json "aucune commande"
printf '# Projet\n- **Vérification complète** : `sh check.sh`\n' >"$REPO/AGENTS.md"
printf 'echo "erreur: test_x a échoué"; exit 1\n' >"$REPO/check.sh"
t "check rouge : arrêt empêché" done-gate stop.json 0 '"decision":"block".*test_x'
t "2e tentative" done-gate stop-active.json 0 '"decision":"block"'
t "3e tentative" done-gate stop-active.json 0 '"decision":"block"'
t "anti-boucle après 3 blocages" done-gate stop-active.json 0 "évite|éviter une boucle"
TEXT='continue' t "nouveau tour" done-gate prompt.json 0 - --baseline
printf 'fn main() { run(); }\n' >"$REPO/main.rs"
printf 'CMD_CHECK=true\n' >"$REPO/AGENTS.md"
t "check vert : arrêt permis" done-gate stop.json 0 -
t_not "vert : aucun blocage" done-gate stop.json "decision"
printf 'notes\n' >"$REPO/notes.md"
printf 'CMD_CHECK=false\n' >"$REPO/AGENTS.md"
t_not "seul un .md a changé : pas de check" done-gate stop.json "decision"
git -C "$REPO" add -A && git -C "$REPO" commit -q -m wip
TEXT='x' t "base" done-gate prompt.json 0 - --baseline
printf 'x = 1\n' >"$REPO/a.py" && git -C "$REPO" add a.py && git -C "$REPO" commit -q -m py
t "code commité pendant le tour, check rouge" done-gate stop.json 0 '"decision":"block"'
mkdir -p "$REPO/.agent-brain" && : >"$REPO/.agent-brain/exempt"
t_not "projet exempté" done-gate stop.json "decision"
