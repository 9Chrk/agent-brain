# 02 — Accueil et Cortex 3D

Périmètre : écran `Accueil` (`features/dashboard/Dashboard.tsx`, `dashboard.css`, `activity.ts`, `cortex/`).

Preuves : `screens/home__normal__1440x900.webp`, `screens/home__normal__1024x700.webp`, `screens/home__avalanche__1440x900.webp`, `screens/home__avalanche__1024x700.webp`, `screens/home__avalanche__fil-activite.webp`, `screens/home__avalanche__barre-du-bas.webp`, `screens/home__avalanche__clic-ligne-echec.webp`.

---

## Points forts

- **Identité forte et mémorable** : le cortex WebGL plein cadre avec ses grappes thématiques et les trois KPI minimalistes à gauche donnent immédiatement du caractère à l'app en `1440×900`.
- **Interactions directes** : ouverture de l'inspecteur de note par `I`, modes `Cortex / Graphe / Isolé`, bouton `Déposer des fichiers` immédiatement accessible.

---

## Problèmes relevés

| # | Gravité | Constat | Preuve / code | Piste de correction |
|---|---|---|---|---|
| 1 | **bloquant** | **Avalanche d'échecs illisible et saturante.** Quand des centaines de PDF échouent : le fil Activité affiche 8/8 lignes de stacktraces `tesseract : Error in pixReadStream…`, la barre du bas fait défiler les mêmes erreurs brutes en boucle, et les toasts s'empilent en doublon (`Échec : Cours2.pdf` + `Échec : Cours2.pdf — tesseract…`). Cliquer une ligne en échec affiche l'infobulle trompeuse « Voir sa note dans le cortex » (alors qu'aucune note n'existe) et ne propose aucune action (`Relancer`, `Effacer`). | `screens/home__avalanche__1440x900.webp`, `data/parcours-resume.md` (`avalanche.interactions`), `Dashboard.tsx:141` | Filtrer le fil Activité aux jobs réellement en cours, afficher une **ligne de synthèse regroupée** cliquable vers un centre de notifications dédié, et regrouper les toasts en rafale. *(Implémenté dans PR #22 Notifications ; cause racine OCR corrigée dans PR #20.)* |
| 2 | **bloquant** | **Collision visuelle sévère à `1024×700`.** Les étiquettes WebGL (`Daily/2026-11-26 / OUVRIR`, `Théorie Info`, `MCP & Hooks`) passent directement **par-dessus** les KPI de gauche (`À réviser 24`, `En cours 165`, `≈ 15,0 M tok en attente`), rendant les chiffres et les labels illisibles. Le bloc `JOURNAL` en bas à droite est coupé. | `screens/home__normal__1024x700.webp` | Réserver une zone de sécurité (marges de projection / recentrage de la caméra Cortex sur la colonne centrale) ou masquer/compacter les étiquettes flottantes qui empiètent sur la bande KPI `< 1200 px`. |
| 3 | **majeur** | **Échecs invisibles en régime normal dans Activité.** `activityOrder(jobs.slice(0, 8))` ne regarde que les 8 premiers jobs : les 70 échecs du scénario `normal` n'apparaissent jamais dans la colonne Activité, et cliquer `70 en échec` ouvre `Historique` sans filtre d'échec (où seules les lignes `appliqué` sont visibles). | `screens/home__normal__1024x700.webp`, `Dashboard.tsx:36`, `data/parcours-resume.md` (`n_en_echec`) | Brancher `N en échec` sur le centre de notifications filtré « Erreurs » (PR #22) et utiliser le compteur serveur `status.failed_open` au lieu de l'échantillon des 300 derniers jobs. |
| 4 | **majeur** | **Message de pause incomplet et potentiellement faux.** En pause globale, l'Accueil affiche « En pause — l'IA attend, la conversion continue. » même quand la conversion est bloquée ou qu'une source (`source:inbox`) est elle-même en pause ; cliquer `Reprendre` peut alors ne rien débloquer de visible. | `screens/home__avalanche__1440x900.webp`, `Dashboard.tsx:46` | Afficher toutes les pauses actives (globale, source, fournisseur, thermique) avec bouton de reprise ciblé ; n'annoncer « la conversion continue » que si aucun bridage thermique `Paused` n'est actif. *(Recoupe Audit ingestion #10–#11.)* |
| 5 | **mineur** | **Débordements récurrents dans la colonne Activité** (17 occurrences relevées en `1440×900`, `1024×700` et `long`) : `ol.hm-trail` et `li.hm-node` débordent horizontalement sur les noms de fichiers longs (`transcript-reunion-12-11 (3).vtt`). | `data/parcours-resume.md` (`home` débordements) | Garantir `min-width: 0` et `overflow: hidden; text-overflow: ellipsis` sur `.hm-node` et `.hm-node-name`, avec infobulle complète au survol/focus. |
| 6 | **mineur** | **Confusion données d'exemple vs coffre vide après onboarding.** Juste après `Terminer` dans la configuration guidée, l'Accueil affiche le cortex de démonstration (`260 notes · 3 coffres · exemple`) alors que tous les compteurs sont à 0. | `screens/onboarding__etape-13.webp`, `Dashboard.tsx:43` | Distinguer visuellement le mode aperçu (badge clair « Aperçu — dépose ta première note pour bâtir ton cortex ») quand le coffre réel est vide. |

---

## Synthèse

L'Accueil est la vitrine de Vault Keeper : superbe en `1440×900` au calme, mais il **casse sur deux cas réels majeurs** : l'avalanche d'échecs (résolu conjointement par **PR #20** + **PR #22**) et les écrans compacts `1024×700` où le Cortex recouvre les KPI.
