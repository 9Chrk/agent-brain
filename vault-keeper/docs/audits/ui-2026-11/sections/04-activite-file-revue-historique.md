# 04 — Activité : À réviser, En cours, Historique

Périmètre : `À réviser` (`features/review/Review.tsx`), `En cours` (`features/queue/Queue.tsx`), `Historique` (`features/history/History.tsx`).

Preuves : `screens/review__normal__1440x900.webp`, `screens/queue__normal__1440x900.webp`, `screens/history__normal__1440x900.webp`, `data/parcours-resume.md`, `data/parcours.json`.

---

## En cours (`queue`)

### Points forts
- Filtres par état immédiatement visibles en haut de page avec liens rapides vers `24 à réviser ›` et `Terminés ›`.
- Confirmation explicite avant `Purger` (action destructrice sur le coffre et l'archive).

### Problèmes relevés

| # | Gravité | Constat | Preuve / code | Piste de correction |
|---|---|---|---|---|
| 1 | **bloquant** | **Contradiction mathématique des compteurs sur la même ligne.** L'onglet `Tous` affiche **248** alors que juste à droite `En file` affiche **900**, `En cours` **90**, `En pause` **4**, `Budget` **12** et `Échec` **200** (total réel : **1 206**). Le badge latéral affiche encore un autre nombre (**165**). L'utilisateur perd toute confiance dans l'état de la file. | `screens/queue__normal__1440x900.webp`, `Queue.tsx:45`, `store.tsx:46` | Calculer `Tous` depuis la somme des états actifs de `status.counts` (et indiquer clairement « 248 affichés sur 1 206 » si la liste est paginée). |
| 2 | **bloquant** | **Explosion DOM : 5 701 à 5 742 nœuds DOM** (3 610 en `many`), sans pagination ni virtualisation. Ralentit le rendu et le navigateur dès que la file dépasse quelques centaines de fichiers. | `data/parcours.json` (`ecrans.queue.mesures`) | Paginer (tranches de 50 avec « Afficher plus ») ou virtualiser la table ; charger côté backend par filtre + offset plutôt que tout garder en mémoire. |
| 3 | **majeur** | **Actions de ligne introuvables au premier regard et colonne `Étape` illisible.** Dans la capture `1440×900`, aucune action (`Prioriser`, `Annuler`, `Réessayer`, `Purger`) n'apparaît à droite des lignes (masquées hors survol ou poussées hors cadre), et la colonne `Étape` n'affiche que de minuscules tirets verticaux (`'''''''''`) sans nom d'étape compréhensible (`convert`, `classify`, `distill`). | `screens/queue__normal__1440x900.webp` | Afficher le libellé d'étape en français (« Conversion », « Classement », « Synthèse ») à côté de la barre de progression et rendre les actions clés visibles (ou regroupées dans une colonne fixe à droite). |
| 4 | **majeur** | **La confirmation de purge (`[role=alertdialog]`) ne se ferme pas à `Échap`.** De même, `.diff` ouvert via `24 à réviser` reste ouvert sur `Échap`. | `data/parcours-resume.md` (`queue` overlays) | Écouter `Escape` pour annuler la confirmation de purge et fermer tout volet ouvert. |
| 5 | **majeur** | **Absence d'actions groupées, de recherche et de tri** (par coffre, priorité, tokens, état). Impossible de filtrer un cours précis ou de relancer un lot d'échecs sans cliquer un par un. *(La relance en masse des échecs est ajoutée sur `main` via PR #20 et dans le tiroir PR #22.)* | `screens/queue__normal__1440x900.webp` | Ajouter une barre de recherche locale, un filtre par coffre et des actions de lot (`Relancer les échecs`, `Annuler la sélection`). |

---

## À réviser (`review`)

### Points forts
- Vue maître-détail très lisible : liste des plans en attente à gauche, justification de confiance et règle appliquée en tête (`Confiance 74 % — …`), diff vert clair, champ de renommage inline et bouton « Voir ce qui est parti » pour la transparence des données envoyées au LLM.

### Problèmes relevés

| # | Gravité | Constat | Preuve / code | Piste de correction |
|---|---|---|---|---|
| 1 | **majeur** | **Traitement fastidieux en lot (24 plans en attente) :** aucun raccourci clavier dédié (`A` accepter, `I` inbox, `R` rejeter, `↑/↓` entre plans) ni action groupée (ex. « Accepter les plans ≥ 90 % »). | `screens/review__normal__1440x900.webp` | Ajouter la navigation clavier `↑/↓` + raccourcis d'action et un filtre/tri par niveau de confiance. |
| 2 | **mineur** | **Jargon technique anglais dans une UI française** : les en-têtes d'opérations affichent `create_note`, `append_bullet` brut au lieu de « Créer la note », « Ajouter à l'index ». | `screens/review__normal__1440x900.webp`, `Review.tsx` | Traduire les types d'`WriteOp` en français lisible. |
| 3 | **mineur** | **Pas de prévisualisation rendue** du Markdown/LaTeX (ex. `$O(n \log n)$` affiché en brut dans le diff vert). | `screens/review__normal__1440x900.webp` | Ajouter un basculeur discret `Diff / Aperçu` (optionnel) pour relire plus confortablement les notes longues. |

---

## Historique (`history`)

### Points forts
- Tableau propre, horodaté, avec indication des fichiers déjà annulés (`1 fichier (1 annulé)`), et double-clic d'armement sécurisé pour `Annuler : 1 h / 24 h / 7 j`.

### Problèmes relevés

| # | Gravité | Constat | Preuve / code | Piste de correction |
|---|---|---|---|---|
| 1 | **majeur** | **Aucun filtre par état ni par coffre.** Quand l'utilisateur clique `70 en échec` depuis l'Accueil (avant PR #22), il arrive sur `Historique` qui ne montre que les 50 dernières entrées dominées par `appliqué`, sans filtre « Échecs » ni recherche. | `screens/history__normal__1440x900.webp`, `data/parcours-resume.md` (`n_en_echec`) | Ajouter des filtres `Tous / Appliqués / Échecs / Ignorés / Annulés` + filtre par coffre + pagination « Charger plus » au-delà de 50 entrées. |
| 2 | **majeur** | **Boutons d'annulation par fenêtre (`1 h`, `24 h`, `7 j`) sans aperçu d'impact** et clic sur `1 h` en timeout lors du test automatisé. L'utilisateur ne sait pas combien de notes seront touchées avant le 2ᵉ clic. | `screens/history__normal__1440x900.webp`, `data/parcours-resume.md` (`history` clic impossible) | Afficher le nombre d'écritures concernées à l'armement (*« Confirmer : annuler 4 écritures ? »*) et vérifier le positionnement/hitbox du groupe `.undo-window`. |
| 3 | **mineur** | **Troncature sur titres longs** (`hist-name`) sans infobulle custom. | `data/parcours-resume.md` (`history` débordements) | Afficher le chemin/nom complet dans la ligne dépliée et en infobulle custom. |

---

## Synthèse

**En cours** concentre les plus gros défauts de la section Activité (compteurs contradictoires, 5 700 nœuds DOM, étapes et actions peu lisibles). **À réviser** est déjà très bon mais gagnerait énormément avec des raccourcis clavier et la traduction des `WriteOp`. **Historique** a besoin de filtres (état/coffre) et d'une pagination.
