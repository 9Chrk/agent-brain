# 01 — Coque, navigation, clavier et performances globales

Périmètre : barre du haut (`App.tsx`), barre latérale (`nav.ts`), barre d'état / ticker et toasts (`Live.tsx`), palette `⌘K` (`Palette.tsx`), écran de démarrage (`Splash.tsx`), navigation clavier et responsive `1024×700` / `1440×900`.

Preuves : `screens/clavier__*.webp`, `screens/home__normal__1024x700.webp`, `screens/home__avalanche__1440x900.webp`, `data/parcours.json` (`mesures`, `clavier`).

---

## Points forts

- **Architecture de navigation claire** : 11 entrées de premier niveau réparties en 3 blocs (démarrage, Activité, Configuration) + Réglages ancré en pied de barre avec 3 onglets internes (Général, Machine, Sécurité).
- **Raccourcis clavier complets et fonctionnels** : `⌘0..9`, `⌘F`, `⌘K`, `⌘B` / `⌘\`, `⌘⇧P` passent tous les tests Playwright (`clavier.raccourcis`).
- **Direction artistique cohérente** : contraste sobre, hiérarchie typographique lisible en `1440×900`, zéro requête réseau externe détectée.

---

## Problèmes relevés

| # | Gravité | Constat | Preuve / code | Piste de correction |
|---|---|---|---|---|
| 1 | **bloquant** | **Compteurs contradictoires entre topbar, barre latérale et écran En cours.** À l'instant T : topbar `1006 en attente ≈ 15,0 M tok`, badge latéral `En cours 165`, onglet `Tous 248`, `En file 900`, `En cours 90`, `Échec 200`. La barre latérale et `Tous` comptent sur l'échantillon tronqué des 300 derniers jobs (`store.tsx:46`), tandis que la topbar et les pastilles d'état lisent `status.counts`. | `screens/queue__normal__1440x900.webp`, `App.tsx:95`, `store.tsx:46` | Alimenter tous les compteurs depuis `status.counts` (source serveur unique) et distinguer explicitement *En cours* (`running`) et *En file* (`queued`). *(Recoupe Audit ingestion #8.)* |
| 2 | **majeur** | **Splashscreen artificiellement lent (médiane 3 087 ms, max 6 677 ms) pour un FCP de 308 ms.** L'utilisateur attend ~3 s devant une animation alors que l'interface est prête en 0,3 s. | `data/parcours.json` (`mesures.mediane`) | Sortir du splash dès que `ready` est vrai (cap visuel ≤ 600 ms) et ne garder la séquence longue qu'au premier lancement. |
| 3 | **majeur** | **Latence de bascule d'écran ~620 ms** (604–714 ms entre sections, contre 5–11 ms entre onglets de Réglages) et **titres `<h1>` dupliqués dans le DOM** pendant l'animation `Scramble` (`"À réviser\nÀ rév⠖⠷⠒⠂"`). | `data/parcours.json` (`bascule_ecran_ms`, `raccourcis.ecrans`) | Découpler le montage WebGL du Cortex du changement de section ou suspendre sans démontage complet ; marquer le calque animé `Scramble` en `aria-hidden="true"` pour éviter la double lecture vocale. |
| 4 | **majeur** | **Doublon de libellé « Rechercher »** entre la barre latérale (`Rechercher` → écran plein-texte `⌘F`) et la topbar (`Rechercher ⌘K` → palette de commandes). Deux boutons identiques produisent deux comportements différents. | `screens/search__normal__1440x900.webp`, `screens/clavier__palette-ouverte.webp`, `App.tsx:171` | Renommer le déclencheur de la topbar en **« Commandes ⌘K »** (ou « Aller à… ⌘K ») pour lever l'ambiguïté. |
| 5 | **majeur** | **Overlays non fermés par `Échap` et absence de piège de focus.** Quatre surfaces restent ouvertes sur `Escape` : inspecteur Cortex ouvert au clic (`.cx-inspector`), confirmation de purge (`[role=alertdialog]`), ajout de coffre (`.vx-add`), rapport qualité (`.vx-lint`). Aucune modale/palette ne piège `Tab`. | `data/parcours-resume.md`, `data/inventaire.md` §4 | Unifier sur une pile de surfaces (`Escape` ferme la surface active, retour du focus au déclencheur, focus trap). *(Partiellement amorcé dans PR #18 Liquid Glass et PR #22 Notifications.)* |
| 6 | **majeur** | **6 boutons du Cortex sans indicateur de focus visible au clavier** (`Jellyfin`, `VPN Local`, `Homelab RPi5`, `Backups`, `Sync Vault`, `GitHub 9Chrk`). | `data/parcours.json` (`clavier.tab_sans_indicateur`), `screens/clavier__tab-18.webp` | Appliquer un anneau `:focus-visible` contrasté (`var(--ring)`) sur les boutons/étiquettes du Cortex. |
| 7 | **mineur** | **Bouton primaire blanc pur (`#fff`)** sur fond très sombre (`#08090D`) : éblouissant visuellement (`Déposer des fichiers`, `Enregistrer`, `Accepter`, `Simuler`). | `screens/drop__normal__1440x900.webp`, `screens/watch__normal__1440x900.webp` | Adopter l'accent primaire dosé (ou contraste maîtrisé) aligné sur la DA. *(Traité dans PR #18.)* |
| 8 | **mineur** | **Déplacement de fenêtre macOS inopérant** : `-webkit-app-region: drag` est ignoré par Tauri v2 sans `data-tauri-drag-region` ni permission `core:window:allow-start-dragging`. | `data/inventaire.md`, PR #17/#18 | Ajouter `data-tauri-drag-region` sur `.topbar` et la permission correspondante. *(Traité dans PR #18.)* |

---

## Synthèse

La structure de navigation tient bien la route et les raccourcis clavier sont solides. Les trois chantiers prioritaires sur la coque sont : **unifier les compteurs sur `status.counts`**, **raccourcir drastiquement le splash et la latence de changement d'écran**, et **standardiser la gestion clavier des overlays (`Échap`, focus trap, `:focus-visible`)**.
