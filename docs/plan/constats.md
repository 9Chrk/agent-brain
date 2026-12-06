# Constats — agent-brain

## Ouverts

### C-001 · brain n'est pas vérifié par shellcheck
- type : dette
- date : 2026-12-06 · par : Jawad
- constat : lint_scripts (hooks/tests/run.sh) ne couvre que les hooks et le script d'installation ; brain et lib/brain/*.sh n'ont que la vérification de syntaxe `sh -n`.
- impact : un défaut de portabilité dans brain ne serait vu qu'à l'usage.
- suite : T-004

### C-002 · Les hooks installés gardent l'ancienne version jusqu'au prochain `brain apply`
- type : piège
- date : 2026-12-06 · par : Jawad
- constat : un correctif de hook mergé ne s'applique sur une machine qu'après `brain apply` ; d'ici là, les anciens faux positifs persistent (sy guard demande en plus de reconstruire le binaire).
- impact : on peut croire un correctif inefficace alors qu'il n'est pas encore installé.
- suite : le rappeler dans la description de chaque PR qui touche hooks/.

## Résolus

<!-- Déplacer ici les constats résolus, avec une ligne « résolu par : … ». -->
