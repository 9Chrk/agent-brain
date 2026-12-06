# shellcheck shell=sh disable=SC2034
# Cas de test de prompt-router (sourcé par run.sh).
TEXT='Merci, rien de spécial.' t_not "message neutre : silence" prompt-router prompt.json "additionalContext"
TEXT="Crée la page d'accueil avec un bouton" t "front + feature" prompt-router prompt.json 0 '"hookEventName":"UserPromptSubmit".*Front/UI.*Nouvelle fonctionnalité'
TEXT="L'appli plante au démarrage, corrige le bug" t "bug" prompt-router prompt.json 0 "systematic-debugging"
TEXT="voici ma clé $AWS, branche-la" t "secret collé : averti sans le recopier" prompt-router prompt.json 0 'secret \(clé AWS\).*systemMessage'
TEXT="voici ma clé $AWS" t_not "la valeur du secret n'est jamais recopiée" prompt-router prompt.json "$AWS"
printf 'x\n' >"$REPO/a.py" && git -C "$REPO" add a.py && git -C "$REPO" commit -q -m a
TEXT='améliore les perfs' t "projet existant hors cadre" prompt-router prompt.json 0 "migration"
mkdir -p "$REPO/docs/plan" && printf -- '---\nphase: 1\nmode: leger\n---\n' >"$REPO/docs/plan/phases.md"
TEXT="Crée la page d'accueil" t "mode léger : rappel front allégé" prompt-router prompt.json 0 'Front/UI : mode léger'
TEXT="Crée la page d'accueil" t_not "mode léger : pas d'exigence de DA" prompt-router prompt.json "DA et maquettes validées"
mkdir -p "$REPO/.agent-brain" && : >"$REPO/.agent-brain/exempt"
TEXT="corrige le bug du bouton" t_not "projet exempté : pas de rappels" prompt-router prompt.json "additionalContext"
TEXT="ma clé $AWS" t "projet exempté : alerte secret maintenue" prompt-router prompt.json 0 "secret"
