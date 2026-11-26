# Ajouter une étape à la visite guidée

1. `app/ui/src/features/tour/steps.ts` : ajouter une entrée dans `TOUR_STEPS` :
   `{ id, target, page?, title, body, placement? }` (français simple, tutoiement, 1 à 3 phrases).
   - `id` unique ; `page` = un id de `app/ui/src/nav.ts` (ouvert avant l'étape) ;
   - `target` = valeur de l'attribut `data-tour` de l'élément à éclairer.
2. Poser `data-tour="<target>"` sur l'élément (sur un `Panel` : prop `tour="<target>"`). Rien d'autre à changer dans le composant. `data-tour="page-head"` existe déjà pour l'en-tête de chaque écran.
3. Si la cible est introuvable, la bulle s'affiche centrée sans projecteur : la visite ne bloque jamais.

Aucun texte dans les composants : tout vit dans `steps.ts`. Le moteur (état, persistance `vk.tour.v1`, géométrie) est dans `tour.ts`.

**Vérifier** : `npm --prefix app/ui test` (ids uniques, pages existantes) puis `just ui` et Réglages → « Relancer la visite guidée ».
