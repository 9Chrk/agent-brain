# 03 — Rechercher et Déposer

Périmètre : écran `Rechercher` (`features/search/Search.tsx`) et écran `Déposer` (`features/drop/Drop.tsx`, après réagencement de la PR #19).

Preuves : `screens/search__normal__1440x900.webp`, `screens/search__normal__1024x700.webp`, `screens/drop__normal__1440x900.webp`, `screens/drop__long__1440x900.webp`, `screens/drop__clic-*.webp`, `data/parcours-resume.md`.

---

## Rechercher

### Points forts
- **Sobriété exemplaire** : 182 nœuds DOM, 0 débordement, 0 erreur console, bascule la plus rapide de l'app (170 ms), gravure ASCII lisible qui laisse toute la place au champ de recherche.
- **Navigation clavier et filtre de coffre intégrés** directement dans le compositeur (`Tous les coffres ▾`).

### Problèmes relevés

| # | Gravité | Constat | Preuve / code | Piste de correction |
|---|---|---|---|---|
| 1 | **mineur** | **Bouton `Réindexer` isolé et flottant** en haut à droite sur le fond gravé sans contexte (ni date de dernière indexation ni nombre de notes indexées). | `screens/search__normal__1440x900.webp` | Regrouper dans un discret bandeau d'état (`303 notes indexées · Réindexer`) avec bordure légère pour ancrer le contrôle. |
| 2 | **mineur** | **Découvrabilité de la syntaxe et de l'état vide** : aucun exemple de requête (tags, expressions, filtres) ni suggestion des recherches récentes/notes récentes quand le champ est vide. | `screens/search__normal__1440x900.webp` | Proposer 2–3 exemples discrets ou les dernières notes consultées sous le compositeur à l'ouverture. |
| 3 | **mineur** | **Collision de libellé** avec `Rechercher ⌘K` dans la topbar (cf. section 01). | `screens/search__normal__1440x900.webp` | Renommer le bouton topbar en `Commandes ⌘K`. |

---

## Déposer

### Points forts
- **Net progrès depuis la PR #19** : compositeur unique à 3 onglets (`Fichiers` / `Chemins` / `Texte`), sélecteur de coffre cible (`Vers [Automatique (aiguillage) ▾]`) aligné avec l'action principale, et colonne « Derniers dépôts » visible immédiatement sans défilement.

### Problèmes relevés

| # | Gravité | Constat | Preuve / code | Piste de correction |
|---|---|---|---|---|
| 1 | **majeur** | **Débordement visible du panneau « Derniers dépôts » dans tous les scénarios** (`1440×900`, `long`, `errors`, `many`, `avalanche`) : `div.panel-body` déborde sur son conteneur, et les noms longs (`dp-name`) sont tronqués sans moyen de lire le nom complet. | `data/parcours-resume.md` (`drop` débordements ×6), `screens/drop__normal__1440x900.webp` | Ajouter `overflow-y: auto; min-height: 0` (ou limiter à 6–7 entrées avec hauteur calculée) sur le conteneur de liste et exposer le nom complet via `Tooltip` custom (pas `title=`). |
| 2 | **majeur** | **Bouton `File complète →` intercepté / sans retour fiable** lors du parcours automatisé (timeout 2 500 ms sur le clic). | `data/parcours-resume.md` (`drop` clic impossible), `Drop.tsx:368` | Vérifier la zone cliquable et le `z-index` / en-tête de panneau qui recouvre ou décale le lien ; augmenter la cible tactile (padding ≥ 4×8 px). |
| 3 | **mineur** | **Promesse inexacte dans la zone de dépôt** : « ✓ Rien n'est écrit dans un coffre sans plan révisable » contredit le fonctionnement réel du moteur qui archive déjà une copie du fichier brut dans le coffre dès l'étape `Archive` (avant `Review`). | `screens/drop__normal__1440x900.webp`, Audit ingestion #30 | Reformuler avec précision : *« Tes notes ne sont modifiées qu'après revue (seule l'archive brute est copiée à l'arrivée) »* — ou déplacer `Archive` après `Review`. |
| 4 | **mineur** | **Coffre `aiguillage…` tronqué** dans les métadonnées des dépôts en attente de classement (`TP7 (5).pdf`, `Notes rapides — séance 8`). | `screens/drop__normal__1440x900.webp` | Remplacer `aiguillage...` par un libellé court clair (`auto` ou `à classer`). |

---

## Synthèse

**Rechercher** et **Déposer** font partie des écrans les plus aboutis de l'app. Quelques correctifs ciblés (débordement de la liste `Derniers dépôts`, cible du bouton `File complète →`, reformulation de la promesse d'archive) suffisent à les rendre impeccables.
