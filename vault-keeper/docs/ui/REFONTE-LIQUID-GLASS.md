# Refonte UX « Liquid Glass » — audit et plan (lot G)

Statut : **plan validé le 2026-11-27** (décisions ci-dessous). Livraison en 4 PR empilées.

Base auditée : branche de la PR #6 (`9Chrk/ui-redesign-ascii-art-72ae72`, commit `1919b10`),
qui inclut les PR #8 à #16. État de départ vérifié dans cette session :

| Vérification | Résultat |
|---|---|
| `npm --prefix app/ui test` (vitest) | vert |
| `npm --prefix app/ui run build` (`tsc --noEmit && vite build`) | vert |
| Captures headless (`vite preview` + Playwright, 1440×900, sombre) | 9 écrans capturés (avant refonte) |

---

## Étape 1 — Audit

### 1.1 Navigation et routage

- Source unique : `app/ui/src/nav.ts` (`SECTIONS` → `PAGES`, `findPage`). C'est un bon point
  d'appui : la refonte réécrit ce fichier, `App.tsx` suit.
- **13 entrées** dans 6 groupes (`start`, `ingest`, `results`, `intel`, `vaults`, `system`) +
  `onboarding` caché. Raccourcis `⌘0–9` et `⌘F` attachés aux pages.
- Routage par état local (`screen` mémorisé dans `localStorage["vk.screen"]`) : pas de
  sous-route. Les onglets internes devront être portés par un identifiant composé
  (`activity:failed`, `system:security`…) pour que `⌘K`, le fil d'Ariane et les liens
  croisés (« voir l'aiguillage ») puissent viser un onglet précis.
- Redondances constatées : `Recherche` (page + `⌘K`), `Déposer` (page + zone de dépôt de
  l'accueil), `File d'attente` / `Historique` (deux vues de la même table de jobs),
  `Coffres` / `Dossiers suivis` (les sources sont déjà un onglet de la carte coffre),
  `Machine` / `Sécurité` / `Réglages` (trois pages de réglages système).

### 1.2 Shell (`App.tsx`, 215 lignes)

| Constat | Impact |
|---|---|
| Topbar : logo + toggle + fil d'Ariane + dock (stats, recherche, pause). `-webkit-app-region: drag` sur toute la barre. | `-webkit-app-region` n'a **aucun effet dans Tauri v2** : il faut `data-tauri-drag-region` + la permission `core:window:allow-start-dragging` (absente de `capabilities/default.json`). La fenêtre n'est aujourd'hui déplaçable que par la barre de titre native. |
| **3 compteurs différents** : topbar = `status.pending_jobs` (backend, rafraîchi toutes les 5 s) ; badge `File d'attente` = jobs `running + queued` comptés côté front sur la liste locale (300 derniers) ; résumé du tableau = `status.pending_jobs`. | Désynchronisation visible entre deux rafraîchissements et dès qu'il y a plus de 300 jobs. → un sélecteur unique `useCounts()`. |
| Widget « Aujourd'hui » : les 24 segments s'allument selon le **nombre de jobs actifs**, pas la consommation. À 0 token avec 1 job, un segment est allumé. | Bug signalé (§3.5 de la mission). Le budget existe dans le profil (`llm.monthly_budget`, `budget.daily_tokens` par fournisseur) → remplissage = consommé / quota, tout éteint à 0. |
| `Ticker` (bandeau défilant en pied, `components/Live.tsx`) | À supprimer (mission §1.B.3). |
| `Toasts` : **un toast par job en échec** (`store.tsx`, `job_updated` → `failed`), 3 simultanés, `last_error` brut dans le texte. Les `log` d'erreur et les refus réseau passent aussi en toast. | Un lot de 116 PDF en échec = 116 toasts. → agrégation par cause racine (incidents) + toasts limités à 2, 2 lignes, jamais de trace. |
| Sidebar repliée : la colonne garde la hauteur pleine, le pied (`usage-card`) est masqué (`aria-hidden`) mais l'espace reste vide. | Mission §1.B.4. |
| Sections repliables (`nav-head` + chevron) et `Panel` repliable partout (`▾`). | Bruit : les panneaux principaux ne doivent pas se replier. |

### 1.3 Composants UI (`components/ui.tsx`, 88 lignes)

Seulement `Panel`, `StateTag`, `StageBar`, `Pre`, `Empty`. **Pas** de Button, Switch,
Checkbox, Select, Tabs, Modal, Drawer, Tooltip. Conséquences :

- `<select>` natifs dans 6 fichiers (`Watchers`, `Destinations`, `Routing`, `AddWizard`,
  `Drop`, `Vaults`) et **checkboxes natives blanches** dans `Vaults` et `Onboarding`
  (visibles sur la capture Coffres).
- Contrôles segmentés réimplémentés à la main dans chaque vue (Coffres, Machine, Modèles).
- Info-bulles : `title=` natif partout (ex. chemin complet sur la cellule `Fichier` de la file,
  `Queue.tsx:64`) — c'est l'info-bulle « bloquée en haut à gauche » signalée dans la
  WebView. → Tooltip ancré (positionnement calculé, portail, sans dépendance lourde).
- `.btn-primary` = fond `var(--fg)` : **bouton blanc pur** en sombre (`app.css:124`).

### 1.4 Styles (`design/tokens.css` 187 l., `design/app.css` 350 l. + 8 css de features)

- Jetons clair/sombre déjà propres (contrastes AA documentés) → on les **étend**, on ne
  repart pas de zéro.
- Verre : `--glass`, `--glass-filter: blur(22px) saturate(170%)`, arêtes via `::before`
  masqué. Le `backdrop-filter` est appliqué au dock, à la palette, aux toasts **et** aux
  panneaux de contenu → double verre sur des surfaces imbriquées, rendu gris/plat car le fond
  (`#08090c` uni + ASCII très atténué) n'a rien à réfracter.
- Grille : `.page` en colonne étroite (≈ 1080 px) décalée à gauche → vide à droite sur
  écran large (capture File d'attente, 1440 px).
- Pas de `tabular-nums` sur les compteurs (tokens, coûts, octets, heures).

### 1.5 Tauri / macOS (`app/src-tauri`)

- `tauri.conf.json` : une fenêtre `main` sans `transparent`, sans `titleBarStyle`, sans
  `windowEffects`. `macOSPrivateApi` absent. Tauri 2 (`tauri = "2"`, feature `tray-icon`).
- Vibrancy native **faisable sans nouvelle dépendance** : Tauri 2 expose `windowEffects`
  (`effects: ["sidebar"]` ou `"underWindowBackground"`, `state: "followsWindowActiveState"`)
  qui exige `transparent: true` et `app.macOSPrivateApi: true` (+ feature Cargo
  `macos-private-api`). Le crate `window-vibrancy` n'est donc pas nécessaire.
  Linux : pas d'effet → fallback CSS. Windows : `mica` possible, fallback CSS sinon.
- Barre de titre : `titleBarStyle: "Overlay"` + `hiddenTitle: true` (macOS) ; marge gauche
  de 78 px sur la topbar pour les feux de signalisation, uniquement sous macOS
  (classe `platform-macos` posée au démarrage).

### 1.6 Backend touché par la mission

- **Flottants du profil TOML** : `auto_threshold: f32` (`crates/vk-config/src/lib.rs:153`) et
  `min_confidence: f32` (`capture.rs:21`) sont sérialisés par `toml::to_string_pretty`
  (`lib.rs:545`) via `f64` → `0.800000011920929`. Correctif : sérialiseur
  `serialize_with` qui passe par la représentation décimale la plus courte du `f32`
  (`format!("{x}")` puis `f64`) — ou passage en `f64`. Test de régression aller-retour.
- Aucune autre commande IPC à créer : toutes les vues fusionnées réutilisent l'API
  existante (`ipc/api.ts`, 45 méthodes). Les incidents groupés se calculent côté front à
  partir des jobs `failed` (`last_error` normalisé).

---

## Étape 2 — Plan de refactorisation en 4 phases

Légende : **C** = créé, **M** = modifié, **S** = supprimé. Chaque phase se termine par
`tsc --noEmit && vite build`, `vitest`, et — pour les phases qui touchent Rust —
`cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`, `scripts/check-boundaries.sh`,
puis captures headless avant/après.

### Phase 1 — Fondations design system & Tauri

| Fichier | Op. | Contenu |
|---|---|---|
| `app/ui/src/design/tokens.css` | M | Niveaux de surface stricts : `--canvas` (`#08090D`), `--halo-1..3` (indigo/violet 5–7 %), `--glass-1-bg` (dégradé 0.06→0.018), `--glass-1-filter` (`blur(24px) saturate(180%)`), `--glass-1-border`, `--glass-1-shadow` (arête `inset 0 1px 0 rgba(255,255,255,.16)` + ombre portée), `--surface-2` (`rgba(255,255,255,.028)`), `--surface-2-border`, `--surface-2-inset`. Équivalents clairs. `--accent` bouton (violet doux + reflet). |
| `app/ui/src/design/glass.css` | C | Classes `.glass-1` / `.surface-2`, bruit SVG inline 1,5 %, halos du canvas (`body::before/after`, statiques), règle « un seul `backdrop-filter` par pile ». |
| `app/ui/src/design/app.css` | M | Grille fluide (`px-8 py-6`, `--page-max: 1440px` tableaux, `--form-max: 1040px` réglages), `tabular-nums` global sur `.num`, retrait des chevrons de panneau, `.btn-primary` → accent violet (fin du blanc pur). |
| `app/ui/src/components/ui/` | C | Un fichier par composant, tous testés (vitest + Testing Library) : `Button.tsx`, `IconButton.tsx`, `Card.tsx` (niveau 2, non repliable), `Switch.tsx`, `Checkbox.tsx`, `Select.tsx` (listbox en verre niveau 1, clavier ↑↓/Entrée/Échap, `aria-*`), `Badge.tsx` / `Pill.tsx`, `Tabs.tsx` (segmentés, `role=tablist`), `Modal.tsx` (portail, focus piégé, Échap), `InspectorDrawer.tsx` (380–440 px, verre niveau 1, Échap / clic hors), `Tooltip.tsx` (ancré par `getBoundingClientRect`, portail, repositionné au scroll — remplace les `title=`), `SettingRow.tsx` (label + description à gauche, contrôle à droite). |
| `app/ui/src/components/ui.tsx` | M | Garde `StateTag`, `StageBar`, `Pre`, `Empty` ; `Panel` devient un alias non repliable de `Card` le temps de la migration, puis supprimé en phase 4. |
| `app/ui/src/components/collapse.ts` | M | Retire `panelKey` / sections repliables (garde le repli de la sidebar). |
| `app/src-tauri/tauri.conf.json` | M | `transparent: true`, `titleBarStyle: "Overlay"`, `hiddenTitle: true`, `windowEffects: { effects: ["sidebar"], state: "followsWindowActiveState" }`, `app.macOSPrivateApi: true`. |
| `app/src-tauri/Cargo.toml` | M | `tauri` feature `macos-private-api`. |
| `app/src-tauri/capabilities/default.json` | M | `core:window:allow-start-dragging` (requis par `data-tauri-drag-region`). Rien d'autre. |
| `app/src-tauri/src/lib.rs` | M | Pose la plateforme dans le webview (classe `platform-macos`) — ou `navigator.userAgent` côté UI si suffisant (préféré : zéro IPC). |

Risque connu : `transparent: true` hors macOS rend la fenêtre transparente sans effet → le
fond CSS opaque (`--canvas` + halos) reste toujours peint ; seule la sidebar laisse passer
le matériau natif sous macOS (`.platform-macos .sidebar { background: transparent }`).

### Phase 2 — Shell global & gestion d'erreurs

| Fichier | Op. | Contenu |
|---|---|---|
| `app/ui/src/nav.ts` | M | 6 entrées : Opérations (`home`, `review`, `activity`), Flux (`vaults`, `intel`), pied (`system`). Onglets déclarés par page (`tabs: [{id,label}]`), id composé `page:tab`, alias des anciens ids (`queue`→`activity:queue`, `history`→`activity:history`, `models`→`intel:models`, `routing`→`intel:routing`, `watch`→`vaults:sources`, `machine`/`audit`/`settings`→`system:*`, `drop`→ ouvre la modale de dépôt) pour ne casser ni `localStorage` ni les liens internes. `⌘1–6`. |
| `app/ui/src/App.tsx` | M | Nouveau shell : sidebar 2 groupes + pied ancré (`justify-between`), sidebar repliée sans vide, topbar 1 ligne (toggle + fil d'Ariane / `⌘K Rechercher…` / pilule moteur), `data-tauri-drag-region` sur les zones vides. |
| `app/ui/src/shell/Sidebar.tsx` | C | Dépliée / repliée, badge `À réviser` seulement si > 0, mini-widget conso au-dessus de `Système`, anneau + tooltip en mode replié. |
| `app/ui/src/shell/Topbar.tsx` | C | Fil d'Ariane (page › onglet), bouton `⌘K`, `EnginePill`. |
| `app/ui/src/shell/EnginePill.tsx` | C | Pastille verte/ambre/rouge (actif / pause ou bridage / incident), `X en attente`, Play/Pause. |
| `app/ui/src/shell/UsageWidget.tsx` | C | Segments = consommé / quota (budget jour ou mois du profil) ; à 0 tous éteints ; sans quota → échelle logarithmique bornée, documentée. Testé. |
| `app/ui/src/shell/counts.ts` | C | **Source de vérité unique** des compteurs (`pending`, `running`, `failed`, `review`) dérivée de `status` + événements ; utilisée par la sidebar, la pilule et Activité. Testé. |
| `app/ui/src/shell/incidents.ts` | C | Agrégation des échecs par cause racine : normalisation de `last_error` (chemins, nombres, ids retirés) → clé ; libellés connus (OCR / langue manquante, fournisseur local injoignable, PDF malformé, budget, réseau refusé). Testé. |
| `app/ui/src/shell/HealthBanner.tsx` | C | Bandeau d'incident pliable en haut du contenu (« 116 fichiers bloqués — dépendance OCR “fra” introuvable ») : `Voir les détails` (→ Activité / Échecs filtré), `Réessayer les échecs` (`retry` par job), `Masquer` (mémorisé par clé d'incident). |
| `app/ui/src/shell/Toasts.tsx` | C | 2 max, 2 lignes max, auto-dismiss 4 s (succès / info), erreurs systémiques routées vers les incidents, jamais de trace brute. |
| `app/ui/src/shell/DropOverlay.tsx` | C | Glisser-déposer global (événement Tauri `drag-drop` + `dragenter` web) → overlay plein écran ; dépôt → sélection du coffre → `submitPaths`. |
| `app/ui/src/shell/DropModal.tsx` | C | Reprend la logique de `features/drop/model.ts` (chemins, texte collé, coffre cible). |
| `app/ui/src/components/Palette.tsx` | M | Command palette + recherche unifiée : commandes, pages/onglets, jobs (nom de fichier), notes (`searchNotes`, debounce). La page Recherche disparaît du menu ; `⌘F` ouvre la palette en mode notes. |
| `app/ui/src/store.tsx` | M | Plus de toast par job en échec ; expose `incidents` et `counts`. |
| `app/ui/src/components/Live.tsx` | S | Ticker supprimé ; `Toasts` déplacé dans `shell/`. |
| `app/ui/src/features/drop/Drop.tsx`, `drop.css` | S | Remplacés par overlay + modale (`model.ts` conservé et ses tests). |

### Phase 3 — Refonte des vues principales

| Fichier | Op. | Contenu |
|---|---|---|
| `features/activity/Activity.tsx` | C | Onglets `En cours & File` / `Échecs` / `Historique`, bouton `+ Déposer des fichiers`. Résumé alimenté par `counts.ts`. |
| `features/activity/JobsTable.tsx` | C | Lignes 44–48 px : `Fichier` (tronqué + Tooltip) · `État` (pill) · `Étape` (mini barre) · `Tokens` (droite, nowrap) · `Prio` · actions icônes horizontales (`Prioriser ↑`, `Annuler`, `Purger`) avec Tooltip ancré. Clic ligne → inspecteur. |
| `features/activity/JobInspector.tsx` | C | Chemin complet copiable, métadonnées, estimation tokens, erreur formatée en bloc mono, `Réessayer` / `Ignorer` / `Purger` (confirmation). |
| `features/activity/HistoryTab.tsx` | C | Contenu de l'actuel `History` (annulation par période, diff, ouvrir dans Obsidian). |
| `features/queue/Queue.tsx`, `features/history/History.tsx` | S | Logique déplacée (`purge.ts`, `history/model.ts` conservés avec leurs tests). |
| `features/review/Review.tsx` | M | Master-Detail : liste des plans à gauche, diff + `Approuver / Modifier / Rejeter` à droite, état vide centré sans panneau. |
| `features/vaults/Vaults.tsx` | M (découpé) | Master-Detail : liste de coffres 220 px (nom, rôle/défaut, nb de sources, `+ Nouveau coffre`), panneau unique avec onglets `Général & Revue` / `Dossiers suivis` / `Rangement & Git` / `IA & Modèles`, menu d'actions (`Rapport qualité`, `Jardiner`, `Renommer`), zone danger `Retirer`. Mini schéma `Sources → Aiguillage → Coffres` cliquable vers `intel:routing`. |
| `features/vaults/VaultList.tsx`, `VaultDetail.tsx`, `tabs/*.tsx` | C | Découpage du fichier actuel (641 lignes). |
| `features/watch/Watchers.tsx` | M→ déplacé | Devient l'onglet `Dossiers suivis` du coffre sélectionné (filtré par coffre) + `+ Suivre un dossier`. |
| `features/intel/Intelligence.tsx` | C | Onglets `Fournisseurs & Modèles` / `Aiguillage & Simulateur`. |
| `features/llm/Llm.tsx` | M | 4 KPI pleine largeur, grille `1 / lg:2` colonnes, sparkline TOK/MIN avec état vide explicite (« Inactif sur les 30 dernières min »), note de priorité alignée à gauche. |
| `features/llm/AddWizard.tsx` | M | Rendu dans `Modal` (3 étapes inchangées côté logique). |
| `features/routing/Routing.tsx`, `Destinations.tsx` | M | Simulateur : ligne 1 champ + `Simuler` même hauteur, ligne 2 extrait repliable ; en-tête `Destinations` fusionné (switch `Où ranger / Quel modèle`, état `Enregistré`, `+ Règle`) ; ligne de règle en grille CSS, `Regex` mono ≥ 38 %. |

### Phase 4 — `Système` & finitions

| Fichier | Op. | Contenu |
|---|---|---|
| `features/system/System.tsx` | C | Onglets `Général & Apparence` / `Machine & Bridage` / `Sécurité & Réseau` / `Profil (TOML)`. |
| `features/settings/Settings.tsx` | M | Lignes `SettingRow` façon Réglages macOS (fond ASCII + opacité plafonnée, thème, relancer le questionnaire) ; l'éditeur TOML part dans `system/ProfileToml.tsx` (C) avec barre `Valider / Enregistrer / Copier`. |
| `features/machine/Machine.tsx`, `machine.css` | M | Jauge CPU + métriques alignées, graphe historique pleine largeur avec état d'attente, profil de régulation = 1 ligne (profil choisi + raison active), jauge de bridage violet/émeraude, encart `Info` Apple Silicon. |
| `features/audit/Audit.tsx` | M | Journal des sorties pleine largeur : `Heure` `HH:MM:SS` (ISO au survol), colonne `Statut` (pills OK / 404 / Erreur), `↑ / ↓ Octets` nowrap à droite, `Motif` tronqué, clic → `InspectorDrawer`. |
| `crates/vk-config/src/lib.rs`, `capture.rs` | M | Sérialisation des `f32` à la décimale la plus courte (`0.8`) + test aller-retour TOML. |
| `components/ui.tsx` | M | Suppression de `Panel` (plus aucun usage). |
| `features/search/*` | M | Le moteur de recherche reste ; la vue pleine page disparaît du menu (palette). La gravure ASCII (`EngravingBackground`) est retirée si elle n'a plus d'hôte — **à confirmer** (question 2). |
| `docs/extending/add-screen.md`, `docs/ui/*`, `STATUS.md` | M | Nouvelle architecture de navigation, composants, captures. |
| Animations | M | `transform` / `opacity` uniquement, `prefers-reduced-motion` respecté (inchangé). |

### Ce qui ne bouge pas

- Aucune commande IPC renommée ni supprimée ; `ipc/mock*.ts` étendus seulement si une vue
  a besoin d'un cas de démo (échecs groupés pour le bandeau d'incident).
- Frontières du dépôt : aucune logique métier dans `src-tauri`, réseau uniquement dans `vk-llm`.
- Onboarding, Splash, Cortex 3D de l'accueil : conservés (l'accueil reçoit seulement les
  nouveaux composants Card / KPI et le raccourci de dépôt).

---

## Décisions (2026-11-27)

1. **Recherche : page conservée.** Elle reste une page pleine dans le groupe Opérations
   (7 entrées au lieu de 6, `⌘1–7`) avec sa gravure ASCII. `⌘K` y ajoute un aperçu rapide des
   notes, et `⌘F` ouvre la page.
2. **Gravure ASCII** : conservée, comme fond de la page Recherche (inchangé).
3. **Vibrancy** : acceptée, l'app est distribuée hors Mac App Store
   (`macOSPrivateApi: true`, `windowEffects: sidebar`).
4. **Widget conso sans budget** : segments éteints, total de tokens en chiffres et lien
   « Définir un budget ». Pas d'échelle logarithmique.
5. **Livraison** : 4 PR empilées sur la PR #6, une par phase.

Ces décisions modifient les phases 2 et 4 : `nav.ts` garde `search` (Opérations : `home`,
`review`, `activity`, `search`), `features/search/*` n'est pas retiré du menu et
`EngravingBackground` reste en place.

### Écart de la phase 1

Le plan retirait en phase 1 les sections repliables de `collapse.ts`. Ce retrait passe en phase 2 :
la barre latérale actuelle s'en sert encore, et elle est réécrite en phase 2. La phase 1 rend
seulement les panneaux non repliables (suppression de `panelKey`).

## Suivi

- **Phase 1 livrée** (branche `9Chrk/liquid-glass-p1-foundations`) : jetons de surface
  (`canvas`, `glass-1`, `surface-2`), `glass.css`, grain inline (`components/Grain.tsx`),
  `components.css`, 11 composants dans `components/ui/` (+ `anchor.ts`, `overlay.ts`),
  `Panel` = alias non repliable de `Card`, grille fluide, bouton principal violet, config Tauri
  (vibrancy, barre de titre en surimpression, `allow-start-dragging`). Tests : 39 nouveaux.
