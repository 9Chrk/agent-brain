# Constats — agent-brain

## Ouverts

<!-- Aucun constat ouvert. -->

## Résolus

### C-002 · Les hooks installés gardent l'ancienne version jusqu'au prochain `brain apply`
- constat : un correctif mergé n'arrivait sur une machine qu'après un pull et un `brain apply` à la main (et une recompilation de sy pour Synapse).
- résolu par : T-005 (`brain update` lancé au démarrage de chaque session : pull, apply complet, recompilation de Synapse)

### C-001 · brain n'est pas vérifié par shellcheck
- résolu par : T-004 (shellcheck -x brain et lib/brain dans lint_scripts)

<!-- Déplacer ici les constats résolus, avec une ligne « résolu par : … ». -->
