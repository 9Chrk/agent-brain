---
name: 9chrk-plan
description: À utiliser au début de toute session de travail sur un projet qui a un dossier docs/plan/, avant de commencer une tâche, quand on termine ou abandonne une tâche, quand plusieurs agents ou sessions travaillent en parallèle sur le même dépôt, quand on découvre un piège ou un constat à garder, ou quand on demande « où en est-on », « qu'est-ce qu'il reste », « reprends le travail ». Remplace task_plan.md / findings.md / progress.md.
---

# 9chrk-plan

`docs/plan/` est la mémoire partagée du projet : plusieurs agents doivent pouvoir s'y retrouver **sans refaire
un travail déjà fait ni marcher sur une tâche déjà prise**. Le script `scripts/plan.sh` fait toutes les
écritures, pour que le format reste lisible par la machine.

```sh
PLAN="${AGENTS_HOME:-$HOME/.agents}/skills/9chrk-plan/scripts/plan.sh"
```

| Fichier | Contenu |
|---|---|
| `a-faire.md` | `- [ ] T-007 · Titre` (à faire) · `- [~] T-007 · Titre — branche \`feat/x\` · depuis …` (en cours) |
| `fait.md` | `- [x] T-007 · Titre — branche \`feat/x\` · date · note` |
| `progression.md` | journal daté (prises, fins, avancées notables) |
| `constats.md` | pièges, découvertes, décisions mineures (les décisions structurantes vont en ADR) |
| `phases.md` | phase courante et critères de sortie (skill `9chrk-phase-gate`) |

## Procédure

1. **En arrivant** : `git pull --rebase`, puis `sh "$PLAN" status`. Lire aussi `constats.md` avant de toucher
   au code (c'est là que sont les pièges déjà rencontrés).
2. **Prendre une tâche** : créer la branche, puis
   `sh "$PLAN" claim T-007 --commit && git push`. Pousser **tout de suite** : c'est ce qui empêche un autre
   agent de la prendre. Si `claim` répond « déjà en cours », choisir une autre tâche, jamais la reprendre.
   Pas de tâche adaptée ? `sh "$PLAN" add "Titre précis et vérifiable" --commit`.
3. **Pendant** : `sh "$PLAN" log "Moteur d'annulation : règles + tests verts"` à chaque étape notable ;
   `sh "$PLAN" note "L'API renvoie 200 même en cas d'échec partiel : lire le champ errors"` dès qu'un piège
   apparaît.
4. **Terminer** (après `9chrk-impact-review` et la vérification locale verte) :
   `sh "$PLAN" done T-007 --note "couverture moteur 93 %" --commit && git push`.
5. **Abandonner / bloquer** : `sh "$PLAN" release T-007 --note "bloqué : contrat d'API non figé" --commit`.
6. **Découper** : une tâche = une responsabilité, faisable en une branche. Trop grosse ? La rendre et ajouter
   les sous-tâches (`add`).

## Règles
- Toujours passer par le script (pas d'édition à la main des lignes de tâche) ; le texte libre autour reste
  libre.
- Une tâche en cours a **toujours** une branche ; jamais `main` (le script refuse).
- Les titres décrivent un résultat vérifiable : ✅ « Écran après annulation : liste rechargée » · ❌ « Front ».
- Migration d'un ancien projet : reprendre le contenu de `task_plan.md` / `findings.md` / `progress.md` dans
  `a-faire.md` / `constats.md` / `progression.md`, puis supprimer les anciens fichiers (avec accord).
- Les identifiants servent de référence partout (commits, PR, ADR) : « Termine T-007 : … ».

## Critères de sortie (fin de session)
- [ ] Aucune tâche `[~]` laissée à ton nom sans raison : soit `done`, soit `release` avec une note.
- [ ] `progression.md` dit où tu t'es arrêté ; les constats utiles sont dans `constats.md`.
- [ ] Les changements du plan sont commités et poussés.

## Exemples
✅ Deux sessions en parallèle : la 1 fait `claim T-003 --commit && git push` ; la 2 fait `git pull`,
`claim T-003` → « déjà en cours », elle prend T-004.
❌ Commencer à coder puis « penser à mettre le plan à jour à la fin » : une autre session a pris la même tâche
entre-temps.
❌ Recréer `task_plan.md` à la racine.

Limite connue : la recherche par texte ignore la casse des lettres non accentuées seulement ; utiliser l'ID.
