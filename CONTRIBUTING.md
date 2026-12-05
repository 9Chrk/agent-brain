# Contribuer à agent-brain

Ce dépôt change le comportement de tous mes agents, sur toutes mes machines : chaque modification se fait avec soin.

## Mise en place

```bash
git clone https://github.com/9Chrk/agent-brain.git agent-brain-dev
cd agent-brain-dev
sh hooks/tests/run.sh && sh scripts/skills-audit.sh   # doit être vert avant toute modification
```

Travaillez dans un clone séparé ou un worktree : les hooks en place dans `~/.agents` refusent d’être modifiés par un agent.

## Branches et pull requests

- **Jamais de travail direct sur `main`.** Une branche par sujet, une PR par branche, puis merge.
- Petits commits fréquents : un hook, une règle ou un gabarit = un commit.
- Message de commit : une à deux phrases en français, claires et courtes.
- Aucune attribution à une IA (`Co-Authored-By`, « Generated with … ») : seuls des co-auteurs humains.

## Conventions

- Scripts en anglais (noms, variables), commentaires et docstrings en français ; une docstring par fonction.
- Hooks en POSIX sh, portables sur macOS, Linux et Git Bash ; tout nouveau hook vient avec ses tests dans `hooks/tests/`.
- Une règle vit dans un seul fichier de `rules/` ; la charte ne fait que renvoyer vers elle.
- Toute architecture ou tout flux dans un document est un diagramme Mermaid.
- Une skill tierce s’ajoute avec son entrée épinglée dans `.skill-lock.json` ; une skill maison porte le préfixe `9chrk-`.
- Toute évolution visible est notée dans `CHANGELOG.md`.

## Vérifications

```bash
sh hooks/tests/run.sh
sh scripts/skills-audit.sh
```
