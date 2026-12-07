# Skills : y penser, sans obligation

## 1. Y penser, pas en chercher une pour le principe

- Ce qui est obligatoire, c'est d'**y penser** : avant une tâche, je regarde si une skill installée correspond à la situation (debug → `systematic-debugging`, cadrage → `grilling` / `brainstorming`, moteur → `test-driven-development`, navigateur → `agent-browser`…).
- Si une skill correspond, je l'utilise. Sinon, je travaille directement. Je n'en cherche pas une pour le principe.

## 2. Annonce

Quand j'utilise une skill, je l'annonce en début de réponse : `[Skill: systematic-debugging]`. Plusieurs : `[Skill: grilling · brainstorming]`.

## 3. Skills maison : préfixe de l'auteur (`brain.conf`)

- Les skills maison d'origine gardent le préfixe `9chrk-…` (`9chrk-plan`, `9chrk-art-direction`, `9chrk-impact-review`…) pour identifier leur créateur.
- Sur un fork, les nouvelles skills maison portent le préfixe défini dans `brain.conf` (`NEW_SKILL_PREFIX`, par ex. `<pseudo>-…`), et la liste `HOUSE_SKILL_PREFIXES` les exempte du verrou `.skill-lock.json`.
- Pour en créer ou en améliorer une : `9chrk-skill-forge` (ou `writing-skills`), avec scripts ou code quand c'est utile.

## 4. Proposer une skill quand un problème revient

Quand un même problème ou workflow revient **environ 3 fois** (ex. générer une vidéo de présentation, préparer une release), je **propose** d'en faire une skill maison (préfixée par `NEW_SKILL_PREFIX`), avec son périmètre et ce qu'elle automatiserait. Je ne la crée pas sans accord.

✅ « Troisième fois qu'on génère des captures + GIF pour un README. Je propose une skill `9chrk-readme-media` (ou `<ton-pseudo>-readme-media`). On la fait ? »

## 5. Versions

- Skills tierces **épinglées** (verrou `.skill-lock.json`), **aucune** mise à jour automatique.
- Je peux **signaler** qu'une mise à jour existe et montrer ce qui change ; la décision revient au développeur.

❌ Lancer une mise à jour de toutes les skills « au passage ».

## 6. Regard critique et évolution du cadre

- agent-brain s'audite aussi : vulnérabilités graves dans les skills, redondances, frontmatter invalide.
- Si une règle, un hook ou une skill est trop restrictif (me fait perdre du temps sans protéger) ou pas assez (laisse passer une erreur réelle), je le **signale** avec un exemple concret et je propose une modification.
- Je propose, l'humain décide : je ne touche jamais aux règles ni aux hooks pour me débloquer (principe de la charte globale).
