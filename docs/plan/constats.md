# Constats — agent-brain

## Ouverts

### C-002 · Les hooks installés gardent l'ancienne version jusqu'au prochain `brain apply`
- type : piège
- date : 2026-12-06 · par : Jawad
- constat : un correctif de hook mergé ne s'applique sur une machine qu'après `brain apply` ; d'ici là, les anciens faux positifs persistent (sy guard demande en plus de reconstruire le binaire).
- impact : on peut croire un correctif inefficace alors qu'il n'est pas encore installé.
- suite : le rappeler dans la description de chaque PR qui touche hooks/.

## Résolus

### C-001 · brain n'est pas vérifié par shellcheck
- résolu par : T-004 (shellcheck -x brain et lib/brain dans lint_scripts)

<!-- Déplacer ici les constats résolus, avec une ligne « résolu par : … ». -->
