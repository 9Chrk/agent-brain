# Audit UX / UI de Vault Keeper — novembre 2026

Audit complet de l'interface Vault Keeper (branche UI `9chrk/sweet-bohr-x45lc4` / PR #19, sur socle PR #6), réalisé par inspection du code source (`data/inventaire.md`), parcours automatisé Playwright headless multi-scénarios (`normal`, `empty`, `long`, `many`, `errors`, `avalanche` en `1440×900` et `1024×700`), analyse visuelle de **221 captures WebP** (`screens/`) et mesures de performance / accessibilité (`data/parcours.json`, `data/parcours-resume.md`).

> **Note de contexte** : cet audit est volontairement couplé aux chantiers parallèles du dépôt — **PR #20** (ingestion PDF/OCR & relance), **PR #22** (système de notifications regroupées), **PR #18** (fondations Liquid Glass) et **PR #7** (onboarding / visite guidée). La colonne *Couverture PR* ci-dessous indique ce qui est déjà résolu ou en cours, et ce qu'il reste à corriger.

---

## Sommaire des analyses par section

| Section | Écrans couverts | Verdict |
|---|---|---|
| [01 — Coque et navigation](sections/01-coque-et-navigation.md) | Topbar, barre latérale, ticker, toasts, palette `⌘K`, splash, clavier | Structure solide, mais compteurs contradictoires, splash 3 s et `Échap` incomplet |
| [02 — Accueil et Cortex](sections/02-accueil-cortex.md) | Accueil, Cortex 3D, fil Activité, scénario `avalanche` | Vitrine réussie en `1440×900` calme ; cassée en `avalanche` et en `1024×700` |
| [03 — Rechercher et Déposer](sections/03-recherche-et-deposer.md) | Rechercher, Déposer | Très aboutis ; débordement mineur sur `Derniers dépôts` et cible `File complète →` |
| [04 — Activité](sections/04-activite-file-revue-historique.md) | À réviser, En cours, Historique | `En cours` est le point faible majeur (compteurs faux, 5 700 nœuds DOM, actions masquées) |
| [05 — Configuration](sections/05-configuration-sources-aiguillage-modeles-coffres.md) | Sources, Aiguillage, Modèles, Coffres | Bonne architecture, mais réglages formulaires fragiles (carte `#4`, regex, `Échap`, scroll) |
| [06 — Système et Onboarding](sections/06-reglages-machine-securite-onboarding.md) | Réglages, Machine, Sécurité, Configuration guidée | `Machine` très propre ; `Sécurité` lourd (5 200 nœuds) ; onboarding sans écran final |

Données brutes : [`data/inventaire.md`](data/inventaire.md) · [`data/parcours-resume.md`](data/parcours-resume.md) · [`data/parcours.json`](data/parcours.json) · [`REPRISE.md`](REPRISE.md).

---

## Top 10 des priorités UX / UI

| Rang | Gravité | Problème | Impact utilisateur | Effort | Couverture PR |
|---|---|---|---|---|---|
| **1** | **bloquant** | **Avalanche d'échecs bruts sur l'Accueil, le ticker et les toasts** (`tesseract : Error in pixReadStream…` × 200+, aucune action de masse, clic sur erreur titré « Voir sa note dans le cortex »). | Rend l'app inutilisable dès qu'un lot échoue. | M | **Traité** : PR #22 (tiroir regroupé + toasts rafale) + PR #20 (cause racine OCR) |
| **2** | **bloquant** | **Compteurs contradictoires partout** : topbar `1006`, badge latéral `165`, onglet `Tous 248` à côté de `En file 900` + `En cours 90` + `Échec 200` (échantillon de 300 jobs vs `status.counts`). | Détruit la confiance dans l'état du moteur. | S | **À faire** (aligner `App.tsx`, `Dashboard.tsx`, `Queue.tsx` sur `status.counts` — Audit ingestion #8) |
| **3** | **bloquant** | **Collision Cortex / KPI à `1024×700`** (`Daily/2026-11-26 / OUVRIR` recouvre `En cours 165` et `≈ 15,0 M tok`). | Accueil illisible sur écran portable 13" / fenêtre compacte. | S–M | **À faire** |
| **4** | **bloquant** | **Explosion DOM dans `En cours` (5 742 nœuds) et `Sécurité` (5 224 nœuds)**, sans pagination ni virtualisation, et débordement horizontal de `Sécurité` à `1024×700`. | Lourdeur mémoire/rendu dès quelques centaines de jobs ou sorties réseau. | M | **À faire** |
| **5** | **majeur** | **Splashscreen de 3 087 ms (médiane) pour un FCP de 308 ms** et **bascule d'écran à ~620 ms** (vs 10 ms entre onglets de Réglages), avec `<h1>` dupliqué par `Scramble`. | Impression de lenteur artificielle à l'ouverture et à chaque navigation. | S–M | **À faire** |
| **6** | **majeur** | **Gestion clavier des overlays cassée** : 4 surfaces ne se ferment pas à `Échap` (`.cx-inspector`, purge `[role=alertdialog]`, `.vx-add`, `.vx-lint`), aucun focus trap, 6 nœuds Cortex sans `:focus-visible`, 1 bouton sans nom accessible dans `Coffres`. | Navigation clavier bloquée / non conforme accessibilité. | M | **Partiel** : fondations dans PR #18 (`Modal`/`InspectorDrawer`) et PR #22 (tiroir) ; à brancher sur toutes les vues |
| **7** | **majeur** | **Lisibilité et actions de `En cours` & `Historique`** : actions de ligne invisibles au premier regard dans `En cours`, étapes réduites à des tirets illisibles, aucun filtre d'état/coffre dans `Historique`, clic `1 h` en timeout. | Impossible de piloter ou diagnostiquer une grosse file efficacement. | M | **Partiel** : « Relancer les échecs » dans PR #20 ; filtres/pagination/actions à faire |
| **8** | **majeur** | **Ergonomie des formulaires de Configuration** : carte `#4 openai` cassée (switch renvoyé à la ligne), `Sources` à sauvegarde ambiguë + champ `Pipeline` libre, `Aiguillage` sans validation de regex, bas de fiche `Coffres` intercepté au clic. | Erreurs de configuration silencieuses et friction visuelle. | M | **À faire** |
| **9** | **majeur** | **Doublon « Rechercher » (`⌘F` vs `⌘K`) + pause globale incomplète** : deux boutons « Rechercher » qui ouvrent deux choses différentes ; l'Accueil masque les pauses de source (`source:inbox`) et peut afficher « la conversion continue » à tort. | Confusion immédiate à l'usage quotidien. | S | **À faire** (Audit ingestion #10–#11) |
| **10** | **majeur** | **Configuration guidée sans écran final** : `Terminer` à la question 12/12 saute brutalement vers le cortex d'exemple (`260 notes · exemple`) sans récapitulatif ni lien `CUSTOM_NEEDS.md`. | Premier lancement déroutant. | S–M | **Partiel** : visite guidée dans PR #7 (Lot C) ; écran récapitulatif final à ajouter |

---

## Synthèse des mesures clés (`data/parcours.json`)

- **Démarrage** : FCP **308 ms**, disparition splash **3 087 ms** (médiane, 4 essais : 2 877 à 6 677 ms), canvas Cortex **3 119 ms**.
- **Bascule d'écran (médiane `normal`)** : `Rechercher` 170 ms · `Machine` 10 ms · `Sécurité` 9 ms · autres écrans principaux **604–671 ms**.
- **Poids DOM (`1440×900`)** : `En cours` **5 742** · `Sécurité` **4 224** (5 224 en `many`) · `Accueil` 639 · `Historique` 624 · `Coffres` 504 · `Modèles` 498 · `Rechercher` 182.
- **Erreurs console** : **0** sur l'ensemble des 14 écrans et 6 scénarios.
- **Fuites réseau externes** : **0** requête hors `127.0.0.1` / `localhost`.

---

## Feuille de route conseillée (après fusion PR #19, #20, #21, #22)

1. **Lot UX-1 — Vérité des chiffres & lisibilité rapide (S)** : unifier tous les compteurs sur `status.counts`, afficher les pauses par source/fournisseur sur l'Accueil, renommer `Rechercher ⌘K` → `Commandes ⌘K`, corriger la carte `#4` de `Modèles` et le débordement `Derniers dépôts` de `Déposer`.
2. **Lot UX-2 — Responsive `1024×700` & performances (M)** : supprimer la collision Cortex/KPI sous `1200 px`, capper le splash ≤ 600 ms, corriger la latence de bascule ~620 ms + `aria-hidden` sur `Scramble`, paginer `En cours` et `Sécurité` (< 800 nœuds DOM).
3. **Lot UX-3 — Accessibilité & composants unifiés (M)** : brancher `Modal`, `Select`, `Switch`, `Tooltip` (PR #18) sur `Coffres`, `Aiguillage`, `Sources`, `En cours` et `Historique` ; fermer tous les overlays sur `Échap` avec retour du focus ; valider les regex inline dans `Aiguillage` ; ajouter les filtres dans `Historique` et l'écran final de l'onboarding.
