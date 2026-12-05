---
name: 9chrk-skill-forge
description: À utiliser quand un même type de problème ou de demande revient d'une session ou d'un projet à l'autre (≈ 3 fois, ex. générer une vidéo de présentation, préparer une release, configurer un projet Tauri), quand l'utilisateur demande de créer ou d'améliorer une skill, quand une règle, un hook ou une skill a bloqué à tort ou laissé passer une erreur, ou pour l'audit périodique des skills, règles et hooks d'agent-brain.
---

# 9chrk-skill-forge

Deux missions (décisions B12 et I4) : transformer ce qui se répète en skill `9chrk-…` **sur proposition**,
et garder un regard critique sur tout le cerveau (skills, règles, hooks) pour le faire évoluer.

```sh
FORGE="${AGENTS_HOME:-$HOME/.agents}/skills/9chrk-skill-forge/scripts"
```

## 1. Repérer la récurrence
Chaque fois que tu refais un travail déjà fait ailleurs (même démarche, mêmes pièges, mêmes commandes) :
```sh
sh "$FORGE/recur.sh" note video-presentation "promo lic-booking : voix off + sous-titres"
```
À 3 occurrences, le script le signale. Vérifie aussi Obsidian (notes de session Synapse) : une récurrence
peut avoir eu lieu sur une autre machine. Ne crée rien à ce stade.

## 2. Proposer (jamais créer d'office)
> « C'est la 3ᵉ fois qu'on fait X (lic-booking, Synapse, Shift Manager). Je propose une skill
> `9chrk-x` : elle se déclencherait quand …, avec un script pour … Je la crée ? »

Pas de proposition si : un seul projet concerné, ou une skill existante couvre déjà le besoin (l'améliorer
alors), ou c'est une contrainte mécanique qu'un hook ou un linter ferait mieux.

## 3. Créer (après accord)
1. `sh "$FORGE/new-skill.sh" x "À utiliser quand …"` → `skills/9chrk-x/` (SKILL.md, scripts/, references/).
2. Rédiger en suivant `skills/writing-skills/SKILL.md` :
   - **description = quand déclencher** (situations, mots de l'utilisateur, symptômes), jamais le résumé de
     la procédure ; en français ; ≤ 1024 caractères ;
   - SKILL.md court (≤ ~150 lignes) : procédure numérotée, règles, critères de sortie, exemples ✅/❌ ;
     le détail lourd va dans `references/`, chargé à la demande ;
   - chaque étape mécanique devient un **script** testé (POSIX sh, ou Python/Node sans dépendance
     exotique, jamais `uv`), code en anglais, docstrings et commentaires en français, `--help`, idempotent.
3. Tester réellement chaque script dans un dossier temporaire ; tester le déclenchement en relisant la
   description face à 3 demandes réalistes (doit déclencher) et 2 voisines (ne doit pas).
4. `python3 "$FORGE/audit.py" --only 9chrk-` sans erreur ; branche, commits petits, PR ; mettre à jour le
   tableau des skills du README d'agent-brain ; `recur.sh forget x`.

## 4. Audit critique (périodique, ou dès qu'un blocage/manque est constaté)
1. `python3 "$FORGE/audit.py"` : frontmatter, liens, scripts, risques (`curl | sh`, secrets, contournement
   de vérifications), redondances entre descriptions.
2. Revue de jugement, en s'appuyant sur les faits de la session et des notes Obsidian :
   | Question | Signal |
   |---|---|
   | Trop restrictif ? | Un hook ou une règle a bloqué un travail légitime ; contournements répétés |
   | Pas assez ? | Une erreur est passée qu'une règle aurait dû arrêter (attribution IA, travail sur `main`…) |
   | Inutile ? | Skill jamais déclenchée depuis longtemps, ou doublon d'une autre |
   | Mal déclenchée ? | Skill pertinente oubliée (description trop vague) ou déclenchée hors propos |
   | Périmée ? | Commande, outil ou chemin qui n'existe plus |
3. Rendre un **rapport court** : constat → proposition concrète (diff de règle, nouvelle description,
   suppression) → impact. Rien n'est appliqué sans accord.

## Interdits
- Modifier une règle, un hook ou une skill **pour se débloquer soi-même** : seul l'utilisateur relâche une
  contrainte (décision D4). Tu proposes, il décide.
- Créer une skill sans proposition acceptée ; créer une skill pour un cas unique.
- Mettre à jour une skill tierce épinglée (`.skill-lock.json`) sans montrer ce qui change.

## Critères de sortie
- [ ] Nouvelle skill : audit sans erreur, scripts testés, description vérifiée sur des cas réels.
- [ ] Audit : rapport remis avec propositions classées par impact ; aucune modification appliquée seule.

## Exemples
✅ 3ᵉ vidéo de présentation → proposition → accord → `9chrk-motion-design` créée avec ses scripts.
✅ Le hook de taille de fichier avertit sur des fichiers générés → proposition : exclure `*.generated.*`.
❌ Assouplir le hook « pas de travail sur main » parce qu'il gêne la tâche en cours.
