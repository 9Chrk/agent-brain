# 05 — Configuration : Sources, Aiguillage, Modèles, Coffres

Périmètre : `Sources` (`features/watch/Watchers.tsx`), `Aiguillage` (`features/routing/Routing.tsx`, `Destinations.tsx`), `Modèles` (`features/llm/Llm.tsx`, `AddWizard.tsx`), `Coffres` (`features/vaults/Vaults.tsx`).

Preuves : `screens/watch__normal__1440x900.webp`, `screens/routing__normal__1440x900.webp`, `screens/models__normal__1440x900.webp`, `screens/vaults__normal__1440x900.webp`, `data/parcours-resume.md`.

---

## Sources (`watch`)

### Points forts
- Cartes bien structurées par dossier surveillé (`ulb`, `scans`, `downloads`, `reunions`) avec sensibilité, politique et filtres d'inclusion/exclusion regroupés au même endroit.

### Problèmes relevés

| # | Gravité | Constat | Preuve / code | Piste de correction |
|---|---|---|---|---|
| 1 | **majeur** | **Modèle de sauvegarde incohérent entre actions voisines.** Cliquer `Pause` agit immédiatement sur le moteur, alors que `Retirer` ou modifier un champ n'est effectif qu'après avoir cliqué le bouton global `Enregistrer` en haut de page (sans bannière « Modifications non enregistrées »). | `screens/watch__normal__1440x900.webp`, `Watchers.tsx:45,96,99` | Afficher une barre persistante « Modifications en attente · Annuler / Enregistrer » dès qu'un champ est modifié ou retiré, et désactiver `Enregistrer` quand l'état est propre. |
| 2 | **majeur** | **Champ `Pipeline` en texte libre** (`cours-pdf`, `ingest-default`, `archive-only`) : l'utilisateur doit deviner le nom exact d'un fichier `.toml` sans liste déroulante ni validation immédiate. | `screens/watch__normal__1440x900.webp`, `Watchers.tsx:57-93` | Remplacer par un `Select` alimenté par la liste des pipelines connus (avec description courte de chaque pipeline). |
| 3 | **mineur** | **5 débordements `coupe-hidden` sur les champs de chemin** (`~/Documents/ULB - Sciences Informatiqu`) et absence de sélecteur de dossier natif (`Parcourir…`) sur chaque source. | `data/parcours-resume.md` (`watch` débordements), `screens/watch__normal__1440x900.webp` | Élargir la colonne `Dossier` (2 colonnes de grille) et ajouter un bouton `Parcourir…` sous Tauri. |

---

## Aiguillage (`routing`)

### Points forts
- Excellente réunion des règles « Où ranger » et « Quel modèle » avec un **simulateur en direct (« Tester un fichier », sans appel au modèle ni réseau)** directement en bas d'écran.

### Problèmes relevés

| # | Gravité | Constat | Preuve / code | Piste de correction |
|---|---|---|---|---|
| 1 | **majeur** | **Regex brutes sans validation en direct.** Une faute de syntaxe dans une expression régulière n'est signalée nulle part dans le formulaire (et côté moteur, une regex `skip` invalide est ignorée silencieusement — Audit ingestion #34). | `screens/routing__normal__1440x900.webp`, `Destinations.tsx:40` | Valider la regex à la frappe avec message d'erreur inline rouge, et proposer des raccourcis lisibles (« Commence par », « Contient », « Extension ») au-dessus du mode regex. |
| 2 | **mineur** | **Cellules `Dossier` vides sans placeholder** (lignes 2 et 6 : `<select>` vide qui paraît cassé alors qu'il signifie « dossier automatique » ou « non applicable ») et **`<select>` natifs** peu harmonieux. | `screens/routing__normal__1440x900.webp` | Afficher une option explicite `(automatique)` / `(non applicable)` et migrer vers le composant `Select` custom (PR #18). |
| 3 | **mineur** | **Troncature `coupe-hidden` sur les regex longues** (`compte[-]rendu|point h`, `mot de passe|password|`). | `data/parcours-resume.md` (`routing` débordements) | Donner plus de largeur à la colonne `Regex` (flex/fr) et afficher l'expression complète au focus ou en infobulle. |

---

## Modèles (`models`)

### Points forts
- KPI en tête de page très lisibles (`Actifs 3/6`, `Tokens 63 k`, `Coût 0,14 $`, `Appels 8`).
- Saisie de clé API en écriture seule avec rappel explicite, et avertissement transparent sur les agents CLI (« L'app ne filtre pas le réseau de l'agent »).

### Problèmes relevés

| # | Gravité | Constat | Preuve / code | Piste de correction |
|---|---|---|---|---|
| 1 | **majeur** | **Rupture d'alignement sur la carte `#4 openai`.** Le cumul des badges `clé manquante` + `en pause` fait passer l'interrupteur `switch` à la ligne suivante, décalant tout le contenu de la carte par rapport à `#5 claude-code` et `#6 openrouter`. | `screens/models__normal__1440x900.webp` | Séparer l'en-tête (`#4 openai` + type + `switch` sur une ligne fixe `flex-nowrap`) et placer les badges d'état (`clé manquante`, `en pause`) sur une ligne secondaire dédiée. |
| 2 | **majeur** | **État contradictoire sur un fournisseur désactivé.** `#4 openai` est désactivé (`switch` OFF) et sans clé API, mais affiche quand même le badge `en pause` et un bouton `Reprendre` actif. | `screens/models__normal__1440x900.webp` | Masquer `Pause / Reprendre` tant que le fournisseur est désactivé ou sans clé API. |
| 3 | **mineur** | **Sparklines `TOK/MIN 30 MIN` vides sur 5 cartes sur 6**, consommant une bande haute importante pour une ligne pointillée plate. | `screens/models__normal__1440x900.webp` | Compacter le graphe quand l'activité est nulle (« aucune activité sur 30 min » sur une ligne) et ne le déployer que lorsqu'il y a des données. |

> *Note méthodologique* : dans `data/parcours-resume.md`, le clic sur `Tester` des cartes `anthropic` et `openai` remonte « toast : ollama répond en 340 ms ». Vérification dans le code (`Llm.tsx:123` et `ipc/demo/index.ts:677`) : le code appelle bien `testProvider(p.id)` ; le toast capturé par Playwright était celui du clic précédent encore affiché pendant la fenêtre de 4,5 s. Ce n'est pas un bug produit.

---

## Coffres (`vaults`)

### Points forts
- **Excellente mise en page maître-détail** (liste de coffres avec indicateur de santé + fiche détaillée).
- Le schéma vertical **`01 Ce qui y arrive`** (Dépôts → Dossiers suivis → Règles d'aiguillage → Sessions d'agents → Préférences → dossier d'arrivée) est l'un des meilleurs éléments pédagogiques de l'application.

### Problèmes relevés

| # | Gravité | Constat | Preuve / code | Piste de correction |
|---|---|---|---|---|
| 1 | **majeur** | **Overlays `.vx-add` (« Ajouter ») et `.vx-lint` (« Rapport qualité ») non fermés par `Échap`.** | `data/parcours-resume.md` (`vaults` overlays), `Vaults.tsx:233,879` | Brancher `Escape` + retour du focus sur le bouton déclencheur (et utiliser `Modal`/`InspectorDrawer` de PR #18). |
| 2 | **majeur** | **1 bouton sans nom accessible et 3 contrôles inaccessibles au clic automatisé** (`(sans nom)`, `Liens automatiques`, `Instantané git` en timeout 2 500 ms). Les contrôles du bas de la fiche sont masqués/interceptés lors du défilement interne (ou recouverts par la barre d'action de sauvegarde). | `data/parcours-resume.md` (`vaults` clics impossibles), `Vaults.tsx:854-863` | Ajouter un `aria-label` explicite sur tous les boutons icône sans texte ; réserver un `padding-bottom` suffisant sous le dernier bloc de `.vx-card` pour que la barre sticky ne recouvre jamais les interrupteurs du bas. |
| 3 | **mineur** | **Fiche très longue sans repère de défilement.** `02 Confidentialité et revue` est tranché à mi-hauteur en bas de `1440×900`, sans sommaire rapide ni indicateur visuel de contenu dessous. | `screens/vaults__normal__1440x900.webp` | Ajouter des ancres discrètes en haut de fiche (`Entrées · Confidentialité · Dossiers · Jardinage`) ou des onglets internes. |
| 4 | **mineur** | **Troncature de chemins longs** (`~/Library/Mobile Documents/iCloud~md~obsidian/Documents/ULB `) et champ description `vx-desc` coupé en scénario `long`. | `data/parcours-resume.md` (`vaults` débordements) | Autoriser `overflow-wrap: anywhere` sur le chemin du coffre ou afficher le chemin complet en infobulle. |

---

## Synthèse

Les écrans de configuration ont une vraie cohérence conceptuelle (`Aiguillage` + simulateur, schéma `Coffres`), mais souffrent encore de **détails d'ergonomie de formulaire** : sauvegarde ambiguë dans `Sources`, regex non validées dans `Aiguillage`, carte `#4` cassée dans `Modèles`, et accessibilité/scroll en bas de fiche dans `Coffres`.
