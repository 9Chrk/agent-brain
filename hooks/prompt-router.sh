#!/bin/sh
# Hook UserPromptSubmit — contexte, jamais bloquant. Selon l'intention du message
# (front/UI, nouvelle fonctionnalité, bug, projet existant hors cadre), injecte le rappel
# utile. Prévient aussi si un secret semble collé dans le message (sans le recopier).
. "$(dirname "$0")/lib/common.sh"
. "$AB_LIB/secrets.sh"
ab_init prompt-router "$@"
AB_EVENT=${AB_EVENT:-UserPromptSubmit}
ab_skipped && exit 0

PROMPT=$(ab_json .prompt)
[ -n "$PROMPT" ] || exit 0
LOWER=$(printf '%s' "$PROMPT" | tr '[:upper:]' '[:lower:]')

# mentions : vrai si le message contient l'un des motifs (ERE, insensible à la casse).
mentions() {
  printf '%s' "$LOWER" | grep -Eq "$1"
}

# phase_line : phase courante et statut de la DA du projet, en une ligne.
phase_line() {
  _pl_ph=$(sed -n -E 's/^phase:[[:space:]]*([0-9]+).*/\1/p' "$AB_PROJECT/docs/plan/phases.md" 2>/dev/null | head -n 1)
  _pl_da=$(sed -n -E 's/^status:[[:space:]]*(.*)$/\1/p' "$AB_PROJECT/docs/design/DA.md" 2>/dev/null | head -n 1)
  echo "phase courante : ${_pl_ph:-inconnue} ; DA : ${_pl_da:-absente}"
}

# reminders : rappels adaptés à l'intention détectée (un par ligne).
reminders() {
  if mentions '(^|[^a-z])(ui|ux|front|interface|écran|ecran|page|composant|component|design|css|tailwind|bouton|button|maquette|mockup|style)([^a-z]|$)'; then
    if ab_light_mode; then
      echo "- Front/UI : mode léger (petit projet) : pas de DA ni de maquettes exigées ; garde une interface sobre et cohérente."
    else
      echo "- Front/UI : $(phase_line). Pas de front avant moteur terminé + DA et maquettes validées ; uniquement des tokens de la DA, aucune valeur en dur."
    fi
  fi
  if mentions '(ajout|ajoute|implémente|implemente|nouvelle fonctionnalité|nouvelle feature|feature|crée|créer|cree|creer|add |implement)'; then
    echo "- Nouvelle fonctionnalité : consulte docs/plan/ (à faire / fait), un module = une fonctionnalité, tests d'abord pour le moteur, puis vérifie tout ce qui s'y rattache (état « après », cohérence avec l'existant)."
  fi
  if mentions '(bug|erreur|error|crash|plante|marche pas|ne fonctionne|fonctionne pas|fix|corrige|régression|regression|stack ?trace|exception|échoue|echoue)'; then
    echo "- Bug : applique systematic-debugging (reproduire, isoler la cause racine, test qui échoue, puis corriger)."
  fi
  if git -C "$AB_PROJECT" rev-parse --git-dir >/dev/null 2>&1 && [ ! -d "$AB_PROJECT/docs/plan" ] &&
    [ -n "$(git -C "$AB_PROJECT" ls-files | head -n 20)" ]; then
    echo "- Projet existant sans docs/plan/ : si c'est un vrai projet, propose la migration vers le cadre (liste des écarts) sans rien appliquer sans accord ; sinon propose de l'exempter."
  fi
}

SECRET=""
if KIND=$(printf '%s' "$PROMPT" | ab_find_secret); then
  SECRET="⚠ Le message semble contenir un secret ($KIND). Ne le recopie nulle part (code, commit, mémoire, journal) et conseille à l'utilisateur de le révoquer s'il a été exposé."
fi
REM=""
ab_exempt || REM=$(reminders)
[ -n "$SECRET$REM" ] || exit 0
CONTEXT=$(printf 'agent-brain (rappels) :\n%s\n%s' "$SECRET" "$REM" | grep -v '^$')
if [ -n "$SECRET" ]; then
  ab_context "$CONTEXT" "agent-brain : ton message semble contenir un secret ($KIND). Pense à le révoquer."
else
  ab_context "$CONTEXT"
fi
exit 0
