# Inventaire UI Vault Keeper (lecture seule)

Racine : `vault-keeper/app/ui/src`. Toutes les références sont `fichier:ligne`. Couverture : navigation, store, raccourcis, Accueil, Déposer, Recherche, Activité (À réviser, En cours, Historique), Configuration (Sources, Aiguillage, Modèles), Réglages, Machine, Sécurité, Splash, Palette, IPC. Partiellement couverts : Coffres (909 lignes, vue d'ensemble seulement), Configuration guidée (Onboarding), Cortex (inspecteur détaillé non lu).

---

## 1. Navigation

**Pas de routeur, pas de hash, pas de paramètre d'URL.** L'écran courant est un état React.

- Définition des écrans : `nav.ts:1-20` (imports) et `nav.ts:57-101` (`SECTIONS`, `PAGES`). Chaque `Page` porte `id`, `label`, `icon`, `blurb`, `C` (composant), `key` (⌘ + touche), `hidden`, `parent` (onglet d'une page parente), `tab` (libellé d'onglet).
- Sections : `start` (sans titre), `activity` « Activité », `config` « Configuration », `system` (pied de barre, `foot: true`, sans titre).
- État : `App.tsx:21-24` `useState(screen)` initialisé par `readPref("vk.screen", "home")`. Si l'id stocké n'existe pas, repli sur `home`.
- Changement : `go(id)` `App.tsx:46-49` (déclenche `fxSweep` si écran différent, puis `setScreen`).
- Persistance : `App.tsx:51-58` écrit `localStorage["vk.screen"]` = JSON (ex. `"queue"`, avec guillemets) et `vk.ascii`. Pour Playwright : `localStorage.setItem("vk.screen", JSON.stringify("queue"))` avant chargement ouvre directement l'écran.
- Lecture : `components/collapse.ts:18-25` `readPref` (JSON.parse, défaut en cas d'erreur).
- Premier lancement : `App.tsx:94` `firstRun = status !== null && status.vaults.length === 0` ; si vrai et écran ≠ `onboarding`, `App.tsx:206-207` remplace tout le contenu par `<Onboarding>`.

### Ids d'écran (ordre de la barre latérale)

| id | libellé affiché | touche | section | fichier composant |
|---|---|---|---|---|
| home | Accueil | ⌘0 | start | features/dashboard/Dashboard.tsx |
| search | Rechercher | ⌘F | start | features/search/Search.tsx |
| drop | Déposer | ⌘1 | start | features/drop/Drop.tsx |
| review | À réviser | ⌘2 | Activité | features/review/Review.tsx |
| queue | En cours | ⌘3 | Activité | features/queue/Queue.tsx |
| history | Historique | ⌘4 | Activité | features/history/History.tsx |
| watch | Sources | ⌘5 | Configuration | features/watch/Watchers.tsx |
| routing | Aiguillage | ⌘6 | Configuration | features/routing/Routing.tsx |
| models | Modèles | ⌘7 | Configuration | features/llm/Llm.tsx |
| vaults | Coffres | ⌘8 | Configuration | features/vaults/Vaults.tsx |
| settings | Réglages (onglet « Général ») | ⌘9 | pied | features/settings/Settings.tsx |
| machine | Machine (onglet de Réglages) | - | pied, `parent: settings` | features/machine/Machine.tsx |
| audit | Sécurité (onglet de Réglages) | - | pied, `parent: settings` | features/audit/Audit.tsx |
| onboarding | Configuration guidée | - | caché (`hidden`) | features/onboarding/Onboarding.tsx |

- Accès à un écran : clic sur `button.nav` (`App.tsx:119-124`, `aria-current="page"` sur l'actif), ⌘ + touche (`App.tsx:72-77`), palette (`Palette.tsx:22`), boutons internes (ex. Dashboard `Dashboard.tsx:64-86`, Queue `Queue.tsx:58,63`, Drop `Drop.tsx:352,367`, Settings `Settings.tsx:54`).
- Onglets : `tabsOf()` `nav.ts:103-110`. Affichés en `role="tablist"` `App.tsx:219-227`, uniquement pour Réglages (Général / Machine / Sécurité). Nom accessible : « Sections de Réglages ».
- Sections repliables : boutons `button.nav-head` (`App.tsx:112-117`) pour les sections avec titre, état mémorisé dans `localStorage["vk.nav.folded"]` (`App.tsx:29`).
- Barre latérale réduite : `localStorage["vk.side.collapsed"]` (`App.tsx:28`), bouton `button.side-toggle` (`App.tsx:154-162`, aria-label « Réduire la barre latérale » / « Déplier la barre latérale »).
- Le titre de page `h1` n'apparaît pas pour Accueil et Rechercher (`App.tsx:210`). Pour les autres, `header.page-head` avec `h1` (texte = `head.label`, `App.tsx:213-217`) et l'accroche `blurb` du tableau ci-dessus.

### Store (`store.tsx`)

- Contexte `VkProvider` `store.tsx:28-118`. Hook `useVk()` `store.tsx:120-124`.
- Champs : `b` (backend, `store.tsx:53`), `status`, `jobs`, `feed` (journal, max 200), `scene`, `refresh`, `toast`, `setHover`, `globalPaused`, `ready` (`store.tsx:12-24`).
- Rafraîchissement toutes les 5 s : `store.tsx:92`. Abonnement aux événements `vk-event` via `b.onEvent` `store.tsx:60-91`.
- Le store ne contient pas l'écran courant : il est dans `App.tsx`.

---

## 2. Éléments globaux

### Barre du haut (`App.tsx:149-180`)

- `header.topbar`, marque « VAULT KEEPER » `App.tsx:150-153`.
- `button.side-toggle` (aria-label « Réduire la barre latérale ») `App.tsx:154-162`. Clic : bascule la barre réduite.
- Zone `div.top-stats` `aria-live="polite"` : texte « N en attente ≈ X tok » (`App.tsx:164-168`), ou « … » avant chargement.
- `button.btn.search-btn` texte « Rechercher ⌘K » (title « Palette de commandes ») `App.tsx:171-174`. Ouvre la palette.
- `button.btn` Pause / Reprendre (`App.tsx:175-178`), title « ⌘/Ctrl+Shift+P ». Clic : `b.setPause({scope:"global"}, !globalPaused)`. Classe `btn-warn` si en pause ; libellé « Reprendre » si en pause, « Pause » sinon.

### Barre latérale (`App.tsx:182-203`)

- `nav aria-label="Écrans"`. Boutons `button.nav` avec libellé (`span.label`) et badge (`span.badge`) pour « À réviser » (nombre de jobs `needs_review`) et « En cours » (`App.tsx:95`, `counts`). Quand la barre est réduite, `aria-label` = libellé + compteur.
- Carte de pied `div.usage-card` « Aujourd'hui » : coût et tokens du jour (`App.tsx:191-200`), `aria-hidden` si réduite.

### Pied de page et ticker (`App.tsx:235`)

- `footer.ticker aria-label="Journal en direct"` (`components/Live.tsx:15-38`). Texte d'attente : « veille · N coffre(s) · N modèle(s) · rien en cours » ou « connexion au cœur… ». Non interactif.
- Toasts `div.toasts role="status"` (`Live.tsx:41-59`) : 3 derniers événements non-info de moins de 4,5 s.

### Palette ⌘K (`components/Palette.tsx`)

- Déclencheur : ⌘K / Ctrl+K (`App.tsx:66-68`), ou bouton « Rechercher ⌘K » (`App.tsx:171`).
- Conteneur : `div.palette-backdrop` (clic dehors = fermeture, `Palette.tsx:39`), `div.palette role="dialog" aria-label="Palette de commandes"`.
- Champ : `input` autoFocus, placeholder « Aller à un écran, lancer une action… » (`Palette.tsx:43-61`). Liste `ul role="listbox"`, options `li role="option"`.
- Entrées (`Palette.tsx:21-27`) :
  - Groupe « Aller à » : une entrée par `PAGES` (libellé de page, par ex. « Accueil », « Rechercher », « Déposer », « À réviser », « En cours », « Historique », « Sources », « Aiguillage », « Modèles », « Coffres », « Réglages », « Machine », « Sécurité », « Configuration guidée »).
  - Groupe « Actions » : « Mettre tout en pause » ou « Reprendre tout » (⌘⇧P) ; « Annuler les écritures de la dernière heure » (appel `undoHours(1)`) ; « Rafraîchir ».
  - Groupe « Coffres » : « Jardiner le coffre <id> » pour chaque coffre (appel `garden(id)`).
- Filtre : texte libre, insensible à la casse, sur libellé + `where` (`Palette.tsx:28-29`). Vide : « Aucun résultat » (`Palette.tsx:81`).
- Navigation : flèches haut/bas (`Palette.tsx:53-58`), Entrée exécute (`Palette.tsx:59`), clic exécute (`Palette.tsx:75`). Survol change la sélection.
- Fermeture : Échap (`App.tsx:78`, `setPalette(false)`), clic dehors, ou après exécution (`Palette.tsx:34`).
- Focus : l'input reçoit le focus à l'ouverture (autoFocus). Pas de piège de focus explicite.

### Splash de démarrage (`components/Splash.tsx`, `components/splashSequence.ts`)

- Rendu toujours monté (`App.tsx:239`). `div.splash role="progressbar" aria-label="Démarrage de Vault Keeper"` (`Splash.tsx:92-100`). `aria-valuetext` = « Prêt » ou libellé de l'étape courante.
- Étapes (`splashSequence.ts:23-26`) : « cœur joint », « profil lu », « file chargée », « fournisseurs ». Une ligne « prêt » apparaît à la fin (`Splash.tsx:118-124`).
- Sortie : classe `out` puis démontage après 560 ms (`Splash.tsx:8,83-88`). Garde-fou : sortie forcée après 8 s (`splashSequence.ts:56` SPLASH_GUARD_MS). Libellé « lent… » après 2,5 s (`splashSequence.ts:58`).
- Mouvement réduit : image fixe, sortie immédiate (`Splash.tsx:56-62`).
- Attention Playwright : le splash bloque les clics tant qu'il est présent. Attendre `.splash` détaché, ou attendre `out`, ou désactiver le mouvement (`prefers-reduced-motion`).

### Fond ASCII

- `AsciiBackground` `App.tsx:147`, désactivé par le réglage « Fond ASCII animé » (`Settings.tsx:31`, `localStorage["vk.ascii"]`). Le fichier `src/ascii/` n'a pas été inventorié.

### Raccourcis globaux (`App.tsx:60-82`, fenêtre `keydown`)

| Raccourci | Effet | Référence |
|---|---|---|
| ⌘B ou ⌘\ (Ctrl hors macOS) | Réduire / déplier la barre latérale | `App.tsx:63-65`, `components/collapse.ts:71-75` |
| ⌘K / Ctrl+K | Ouvrir / fermer la palette | `App.tsx:66-68` |
| ⌘⇧P / Ctrl+Shift+P | Pause / reprise globale | `App.tsx:69-71` |
| ⌘ + touche de page (0-9, F) | Aller à l'écran (voir tableau) | `App.tsx:72-77` (clé = `PAGES.key`) |
| Échap | Ferme la palette | `App.tsx:78` |

Autres raccourcis, locaux à un écran :

| Raccourci | Écran | Référence |
|---|---|---|
| `/` | Rechercher : place le curseur dans le champ | `features/search/Search.tsx:84-94` |
| Entrée (sans Maj) | Rechercher : lance la recherche ; Échap vide le champ | `Search.tsx:152-168` |
| ↑ (champ vide) | Rechercher : reprend la dernière requête | `Search.tsx:164-167` |
| ↓ (champ vide) | Rechercher : va au premier résultat | `Search.tsx:158-163` |
| ↑ ↓ / Échap dans un résultat | Rechercher : navigue / rend le champ | `Search.tsx:171-188` |
| I, Échap, R, Espace, flèches gauche/droite | Accueil (cortex 3D, quand le conteneur a le focus) : détail, fermer, recentrer, rotation, voisins | `features/dashboard/cortex/Cortex.tsx:161-185` (fonction `onKey` à 161) |
| ⌘S / Ctrl+S | Coffres : enregistre si modifié | `features/vaults/Vaults.tsx:72-83` |
| ⌘Entrée / Ctrl+Entrée | Déposer (champ de texte) : envoie | `features/drop/Drop.tsx:150` |
| Entrée ou Espace | Déposer : zone de dépôt ouvre le sélecteur de fichiers | `Drop.tsx:266-270` |
| Chiffres 1 à 9, Entrée, Retour arrière / Alt+← | Configuration guidée : option, suivant, précédent | `features/onboarding/Onboarding.tsx:190` (commentaire), listener à 218 |

---

## 3. Écrans, un par un

Format : **Libellé affiché** — fichier. Puis éléments interactifs (texte visible exact, ou aria-label), et ce que chacun déclenche.

### 3.1 Accueil (id `home`) — `features/dashboard/Dashboard.tsx`
Aucun `h1` de page (`App.tsx:210`). Titre interne : `h1` « Ton cortex » (`Dashboard.tsx:56`), eyebrow « Accueil ».
- Le cortex 3D (`Cortex`, chargé en différé, `Dashboard.tsx:14`) est une scène WebGL : `features/dashboard/cortex/Cortex.tsx`. Données : en navigateur (`isTauri()` faux), `MOCK_CORTEX` (`Dashboard.tsx:43`, `ipc/mock-cortex.ts:482`), badge « exemple » affiché (`Dashboard.tsx:59`).
- Attente du chargement : `div.cx-wait aria-busy="true"` (`Dashboard.tsx:50`). Échec de rendu : `div.cx.cx-empty role="img" aria-label="Cortex indisponible"` (`Cortex.tsx:183`).
- Zone `aria-label="Aujourd'hui"` (`Dashboard.tsx:63`) :
  - `button.hm-stat` « À réviser » + compteur + « ton accord est attendu » ou « rien en attente » → `go("review")`.
  - `button.hm-stat` « En cours » + compteur + « ≈ N tok en attente » → `go("queue")`.
  - `button.hm-stat` « Appliqués aujourd'hui » + compteur + « aucun échec » ou « N en échec » → `go("history")`.
- `div.hm-cta` : texte d'état (« Au repos », « N fichier(s) en route vers tes coffres », « En pause — l'IA attend, la conversion continue. ») et `button.btn.btn-primary` « Déposer des fichiers » → `go("drop")` (`Dashboard.tsx:86-89`).
- Fil d'activité `aside aria-label="Fil d'activité"` (`Dashboard.tsx:92`) :
  - Pour chaque job récent : `button.hm-node-btn` (texte = nom du fichier, title « Ouvrir la revue » ou « Voir sa note dans le cortex »). Clic : `go("review")` si `needs_review`, sinon `cx.focusJob(j)` (mise au point dans le cortex, pas d'écran). Survol : onde sur le nœud.
  - Si vide : « Rien en cours. » + `button.hm-link` « Déposer un fichier » (→ drop) + `button.hm-link` « suivre un dossier » (→ watch) (`Dashboard.tsx:100-104`).
  - Journal : `h3` « Journal », items du feed, ou « Le journal se remplit au fil des événements. » (`Dashboard.tsx:162`).
- `header.hm-intro` : « N notes · N coffres » (`Dashboard.tsx:58`).
- Cortex (`Cortex.tsx`) :
  - Dock `div.cx-dock`: `role="tablist" aria-label="Mode de visualisation"` avec onglets **« Cortex »**, **« Graphe »**, **« Isolé »** (`Cortex.tsx:12-16`, `:327-343`).
  - Bouton **« Impulsion »** (title « Propager une onde depuis la note focale », `Cortex.tsx:345`) → onde.
  - Bouton icône réticule, `aria-pressed`, title « Afficher / masquer le réticule » (`Cortex.tsx:353-358`).
  - Bouton icône rotation, `aria-pressed`, title « Rotation automatique (Espace) » (`Cortex.tsx:368-374`).
  - Bouton principal `button.cx-primary` title « Détail de la note (I) », texte = libellé de la note + « / » + « OUVRIR » ou « FERMER » (`Cortex.tsx:234-238`). Ouvre/ferme l'inspecteur.
  - Inspecteur `aside.cx-inspector aria-label="Détail de la note"` : bouton `aria-label="Fermer le détail"` (`Cortex.tsx:253`), sections « Extrait », « Tags », liste de voisins (boutons qui recentrent, `Cortex.tsx:312`). Champs : Coffre, Liens (in / out), Région corticale, Dernière sync.
  - Le conteneur `div.cx` a `aria-label` décrivant les raccourcis (`Cortex.tsx:194`).

### 3.2 Rechercher (id `search`) — `features/search/Search.tsx`
Pas de titre de page visible (`App.tsx:210`). Titre dans l'état vide : `h1` « Que cherches-tu dans tes coffres ? » (`Search.tsx:250`). `h1.sr-only` « Recherche » quand il y a des résultats (`:265`).
- `label.sr-only` « Rechercher dans les coffres » → `textarea#search-q`, placeholder « Titres, tags, contenu… (Entrée pour lancer) » (`Search.tsx:203-216`). Entrée lance la recherche (`:152-156`).
- `label.vault-select` avec `select` (option vide « Tous les coffres », puis un par coffre) (`Search.tsx:218-229`). Filtre pour la prochaine recherche.
- `button[type=submit].send` `aria-label="Lancer la recherche"` title « Entrée », désactivé si champ vide ou occupé (`Search.tsx:230-232`).
- `button.btn.btn-sm.btn-ghost` « Réindexer » (title « Relire les coffres et mettre l'index à jour ») → `b.reindexNotes()`, toast « Index mis à jour : N note(s) » ou « Index déjà à jour » (`Search.tsx:242-245`, `:139-147`).
- Suggestions « Récentes » : `div.recent aria-label="Recherches récentes"`, boutons `button.recent-q` (texte = requête). Stockage `localStorage["vk.search.recent"]` (`Search.tsx:58,71`). Affichées en état vide (`:252-261`) et en bas (`:274-283`).
- Résultats (thread `aria-live="polite"`):
  - Par tour : pastilles `button.vcount` (title « Ne garder que <coffre> ») → filtre par coffre (`Search.tsx:320`).
  - Par résultat : `h3` contenant `button.hit-open` (title « Ouvrir dans Obsidian (Entrée) ») → `openNote(vault, path)`, toast « Ouverture dans Obsidian : … » ou erreur (`Search.tsx:337-341`, `:120-127`).
  - `button.btn.btn-sm` « Ouvrir » → même action (`Search.tsx:356`).
  - `button.btn.btn-sm` « Copier le lien » (texte à vérifier dans `TurnView`, lignes 360+) → copie `[[nom]]`, toast « Lien copié : … » ou « Presse-papiers indisponible » (`Search.tsx:360`, `:129-137`).
- États : après une requête en erreur, `hits: []` avec `error` (`Search.tsx:112`). Le texte d'erreur et d'absence de résultat est dans `TurnView` (lignes 300+, non lu).
- Fond gravé `EngravingBackground` (`Search.tsx:239`), teinte `localStorage["vk.search.tint"]`.

### 3.3 Déposer (id `drop`) — `features/drop/Drop.tsx`
- Titre : `h1` via `header.page-head`, libellé « Déposer ». Accroche : « Fichiers, chemins ou texte collé : choisis le coffre et suis chaque dépôt. »
- Bandeau si pause globale : `div.dp-banner role="status"`, texte « Ingestion en pause. » ; `button.btn.btn-sm` « Reprendre » → `setPause(global, false)` (`Drop.tsx:214-225`).
- Onglets `div.segmented role="tablist" aria-label="Type de dépôt"` : **« Fichiers »**, **« Chemins »**, **« Texte »** (`Drop.tsx:13-17`, `:233-251`). Flèches gérées par `onTabKey`.
- Onglet Fichiers :
  - Zone `div role="button"` aria-label : en Tauri « Zone de dépôt : glisse des fichiers ici, ou appuie sur Entrée pour saisir des chemins ». Hors Tauri (navigateur) : « Zone de dépôt : glisse des fichiers ici, ou appuie sur Entrée pour … » (texte complet à `Drop.tsx:263`). Clic ou Entrée/Espace → `pickFiles()`.
  - Texte visible : « Glisse tes fichiers ici » (ou « Lâche, je m'en occupe » pendant le survol), « PDF, Word, Markdown, HTML, images, exports ChatGPT / Claude… », « Ils partent dès que tu les lâches. », « Rien n'est écrit dans un coffre sans plan révisable ».
  - Action d'en-tête : en Tauri `button` « Saisir des chemins » (bascule onglet) et `button.btn-primary` « Choisir des fichiers… » → `pickFiles` (`Drop.tsx:172-180`). Hors Tauri, le bouton ouvre `input` fichiers (`Drop.tsx:397`).
- Onglet Chemins : `textarea#dp-paths` (placeholder « /Users/moi/Documents/cours.pdf » + « ~/Téléchargements/export.zip ») (`Drop.tsx:287-296`). Bouton `btn-primary` « Ajouter » ou « Ajouter N fichier(s) » → `sendPaths()` (`Drop.tsx:183-185`).
- Onglet Texte : `input#dp-title` (placeholder « Note du <date> », facultatif) (`Drop.tsx:309-317`) ; `textarea#dp-text` (placeholder « Colle ici une conversation, des notes, un article… ») (`Drop.tsx:320-329`). Bouton « Envoyer » → `sendText()` (`Drop.tsx:187-189`).
- Destination : `label` « Vers » + `select#dp-vault` (option « Automatique (aiguillage) » puis coffres) (`Drop.tsx:342-347`). Lien `button.dp-link` « Voir les règles » → `routing` (`Drop.tsx:352`).
- Panneau « Derniers dépôts » (`Drop.tsx:363`) : lien `button.dp-link` → `queue` (`:367`). Vide : « Rien de déposé pour l'instant. Glisse un fichier pour le voir avancer ici, étape par étape. » (`:373`).
- Glisser-déposer natif (`onDragEnter`/`onDrop`, `Drop.tsx:195-…`) : désactivé en Tauri.
- Erreurs d'envoi et toasts : via `toast` du store (non détaillé).

### 3.4 À réviser (id `review`) — `features/review/Review.tsx`
- Panneau vide : titre « En attente », texte « Rien à revoir. Les plans en attente apparaîtront ici. » (`Review.tsx:55`).
- Liste : `Panel` « En attente (N) » ; `li` cliquable → sélection (`Review.tsx:59-62`).
- Plan d'écriture (panneau « Plan d'écriture », `:69`) :
  - `button.btn.btn-primary` « Accepter » → `approve(job, plan édité)`, toast « Plan appliqué (annulable) » (`:73`).
  - `button.btn` « Envoyer en Inbox » → `sendToInbox`, toast « Envoyé en Inbox » (`:76`).
  - `button.btn.btn-danger` « Rejeter » → `reject`, toast « Rejeté » (`:79`).
- `input.inline-edit` placeholder « Renommer la note… », `aria-label="Nouveau titre"` (`:96`).
- `div.diff role="table" aria-label="Différences"` (`:99`).
- `button.btn.btn-ghost` « Voir ce qui est parti » / « Masquer » suivi de « (N caractères, secrets masqués) » (`:111`) → affiche le prompt.

### 3.5 En cours (id `queue`) — `features/queue/Queue.tsx`
- Panneau title « Jobs en cours » (`:41`).
- Filtres `div.chips role="tablist" aria-label="Filtrer par état"`, `button role="tab"` : « all » (libellé « Tous » à vérifier, `:45`) puis les états ACTIFS (`queue/Queue.tsx:10`) : queued, running, paused, waiting_budget, failed, libellés via `STATE_LABEL` (`api.ts:352-362`) : « en file », « en cours », « en pause », « budget », « échec ».
- Pied de liste : texte « ≈ N tokens en attente » ; `button.btn.btn-sm.btn-ghost` « N à réviser » (si > 0) → `review` ; `button.btn.btn-sm.btn-ghost` « Terminés » → `history` (`Queue.tsx:52-66`).
- Vide : « Rien en cours. Les fichiers déposés ou détectés apparaissent ici le temps de leur traitement. » (filtre « all ») ou « Aucun job dans cet état. » (`Queue.tsx:71`).
- Actions par ligne :
  - `button.btn.btn-sm` « Réessayer » (états failed, cancelled, waiting_budget, paused) → `retry` (`:100`).
  - `button.btn.btn-sm` icône, `aria-label="Prioriser"`, title « Passer devant » → `setPriority(+10)` (`:106`).
  - `button.btn.btn-sm` « Annuler » → `cancel` (`:109`).
  - `button.btn.btn-sm.btn-danger` « Purger » (job failed non purgé) → affiche la confirmation `role="alertdialog" aria-label="Confirmer la purge"` avec texte « Purger ce job ? Ses écritures dans le coffre seront annulées et son archive brute supprimée. », boutons « Confirmer » (`btn-danger`) et « Annuler » (`:116-126`). Confirmer → `purge`.

### 3.6 Historique (id `history`) — `features/history/History.tsx`
- Panneau title « Écritures ».
- `div.row.undo-window role="group" aria-label="Annuler les écritures récentes"` : libellé « Annuler : » et boutons « 1 h », « 24 h », « 7 j » (`WINDOWS`, `History.tsx:11-15`). Premier clic = armement (classe `btn-warn`), second clic = `undoHours(h)` ; toast « N écriture(s) annulée(s) » et avertissement si fichiers modifiés depuis (`:27-40`).
- `button.btn.btn-sm.btn-ghost` « Rafraîchir » (`:114`).
- Liste `ul.hist` ; ligne `button.hist-row` `aria-expanded` (texte : nom source, libellé d'état via `STATE_LABEL`, coffre, résumé des fichiers, date). Clic : déplie (`:127`).
- Vide : « Aucun résultat pour l'instant : les jobs terminés apparaîtront ici. » (`:122`).
- Dans le détail :
  - `button.btn.btn-sm` « Défaire ces écritures » si applied et des fichiers non annulés → `undoJob`.
  - `button.btn.btn-sm.btn-ghost.danger-text` « Purger » → confirmation `role="alertdialog" aria-label="Confirmer la purge"`, texte « Ses écritures seront annulées et son archive brute supprimée. », boutons « Confirmer » (`btn-danger`) et « Annuler » (`:139-155`).
  - Fichiers : `button.btn.btn-ghost` (texte : libellé de type + chemin, « annulé » si reverted) → affiche le diff `div.diff role="table" aria-label="Différences"` (`:164`, `:175`). Avertissement « Le fichier a été modifié depuis l'écriture. » si `changed_since`.
  - `button.btn` « Ouvrir dans Obsidian » (désactivé si `!canOpen(f)`) → `openInObsidian` (`:168`).
  - Erreur du job : `p.empty` avec `last_error`.

### 3.7 Sources (id `watch`) — `features/watch/Watchers.tsx`
- Panneau title « Surveillés » (`:31`).
- `button.btn.btn-sm` « + Ajouter » → ajoute un watcher vide (id `wN`, pipeline `ingest-default`, include `*`, exclude `.*`, `*.tmp`) (`:34-44`).
- `button.btn.btn-sm.btn-primary` « Enregistrer » → sauvegarde du profil, toast « Watchers enregistrés (redémarrage des watchers) » (`:45`).
- Vide : « Aucun dossier surveillé. Le glisser-déposer reste disponible. » (`:51`).
- Par watcher (fieldset) : champs `label` : « Dossier » (`input`, placeholder « ~/Documents/Cours »), « Coffre » (select), « Pipeline » (input), « Sensibilité » (select), « Politique » (select), « Inclure », « Exclure » (inputs CSV) (`:57-93`).
- `button.btn.btn-sm` « ⏸ Pause » ou « ▶ Reprendre » → `setPause(source, …)` (`:96`).
- `button.btn.btn-sm.btn-danger` « Retirer » → retire du profil (sans enregistrer, `:99`).

### 3.8 Aiguillage (id `routing`) — `features/routing/Routing.tsx` et `Destinations.tsx`
- Bascule `div.segmented role="group" aria-label="Table à éditer"` : `button` « Où ranger » / « Quel modèle » (`Routing.tsx:67-72`).
- `button.btn.btn-sm.btn-primary` « Enregistrer » / « Enregistré » (désactivé si rien à sauver) (`:75`).
- Panneau « Tester un fichier » (`id="simulateur"`, `:85`) : `input aria-label="Nom de fichier"` (placeholder « cours-algebre-ch3.pdf », requis), `textarea aria-label="Contenu"`, `button.btn.btn-primary` « Simuler ↵ » (`:87-89`). Résultat : `ol.chain aria-label="Parcours du fichier"` (`:92`). Sans appel au modèle ni réseau.
- Onglet « Où ranger » (`Destinations.tsx`) :
  - `button.btn.btn-sm` « + Règle » (`:19`).
  - Par règle : `input aria-label="Regex"`, `select` (quoi : nom/contenu), `select` (action), `select` (coffre), `select` (dossier, désactivé si action ≠ route), `button aria-label="Monter"`, `button aria-label="Descendre"`, `button.btn-danger` « Supprimer » à vérifier (`:40-79`).
  - Vide : « Aucune règle : tout passe par le classement automatique. » (`:88`).
- Onglet « Quel modèle » (`Routing.tsx:151-224`) :
  - `button.btn.btn-sm` « + Route » (`:151`).
  - Par route : `input aria-label="Nom de la route"`, `select aria-label="Type de document"`, `select aria-label="Fournisseur"`, `input aria-label="Modèle"` (placeholder « modèle (défaut) »), `select aria-label="Action"`, `select aria-label="Relecteur"`, `button aria-label="Monter"`, `button aria-label="Supprimer"` (`:171-216`).
  - Vide : « Aucune route : chaque document part vers le modèle par défaut (politique « … »). » (`:224`).

### 3.9 Modèles (id `models`) — `features/llm/Llm.tsx`, `AddWizard.tsx`, `KeyInput.tsx`
- Statistiques `div.llm-stats role="group" aria-label="Aujourd'hui"` (`Llm.tsx:31`).
- Panneau title « Fournisseurs » (`:64`) :
  - `button.btn.btn-sm.btn-accent` « Ajouter un modèle » (désactivé sans profil) → ouvre l'assistant (`:67`).
  - Vide : `b` « Aucun modèle configuré » + « Ajoute un modèle local, une API ou un agent CLI : l'assistant détecte ce qui est déjà installé. » + `button.btn.btn-primary` « Ajouter un modèle » (`:74-82`).
- Par fournisseur (article) :
  - `button role="switch" aria-label="Désactiver <id>" | "Activer <id>"` (`:137-142`).
  - `span.dots role="img" aria-label="N tokens sur les 30 dernières minutes"` (`:149`).
  - `button.btn.btn-sm` « ⏸ Pause » / « ▶ Reprendre » (`:181`).
  - `button.btn.btn-sm` « Tester » (désactivé si fournisseur désactivé) → `testProvider` (`:184`).
  - Pour les API : `KeyInput` (`KeyInput.tsx`) : `input type=password` placeholder « clé API (écriture seule) », `aria-label="Clé API <id>"`, bouton (désactivé si vide). Écriture seule (`setSecret`). Non lu en détail.
  - Agent CLI : note « L'app ne filtre pas le réseau de l'agent… » (`:…`).
- Assistant `AddWizard.tsx` (titre de dialogue « Ajouter un modèle », `:88`) :
  - Étapes `ol.wiz-steps aria-label="Étapes"`. Étape 1 : cartes `button.wiz-type` (types choisis par `choose(kind)`, libellés dans `TYPES`) (`:107-118`).
  - Étape 2 selon le type : `div.segmented aria-label="Serveur local"` (`:205`), `div.segmented aria-label="Fournisseur API"` (`:307`), boutons de modèles `chip` (`:234`), agents détectés `button.wiz-agent` (`:282`), « Aucun modèle installé… » + `button` « Réessayer » (`:242-255`), « Aucun agent connu (claude, codex, gemini, qwen) dans le PATH… » + « Réessayer » (`:292-293`).
  - Champs (`label`) : « ID » (`input`, pattern `[A-Za-z0-9_-]+`), « URL » (placeholder « https:// … » ou URL Ollama), « Commande », « Adaptateur » (select), « Modèle rapide » (placeholder « identifiant du modèle » ou « (défaut de l'agent) »), « Modèle intelligent » (placeholder « (optionnel) ») (`:325-359`).
  - Navigation : `button.btn` « ← Retour » ; `button.btn.btn-primary` « Suivant » ou « Valider » (désactivé si `validation`, erreur en `p.wiz-err role="alert"`) (`:137-143`).
  - Test : `button.btn` « Tester » (`:169`), puis `button.btn.btn-primary` « Fermer » (`:186`).

### 3.10 Coffres (id `vaults`) — `features/vaults/Vaults.tsx` (909 lignes, vue partielle)
- Barre d'en-tête : `button.btn.btn-sm.btn-ghost` « Rapport qualité » (`:416`) ; `button.btn.btn-sm.btn-ghost` « Jardiner » (title « Relie les notes entre elles et colore le graphe (annulable) », `:419`).
- Liste `aside.vx-list aria-label="Tes coffres"` : `button.vx-add-btn` « Ajouter » (title « Ajouter un coffre Obsidian existant », `:116`) ; `ol.vx-items` navigable au clavier (↑ ↓, `:120`) ; `button.vx-item` par coffre (`:126`), étoile `span.vx-star` (coffre par défaut).
- Panneau « Ajouter un coffre existant » (`div.vx-add`) : `input aria-label="Dossier à analyser"` (placeholder « ~/Obsidian ») et `button.btn.btn-primary` « Détecter », `button.btn.btn-sm.btn-ghost` d'annulation (`:233-258`).
- Éditeur d'un coffre : titre `h2.vx-title` avec `button aria-label="Renommer"` (`:369-375`) ; champ « Nouvel identifiant » (`aria-label`, `:390`) + boutons de validation et « Annuler » (`:391-394`).
- Champ description : placeholder « Ajoute une phrase : à quoi sert ce coffre ? (aide l'aiguillage à choisir) » (`:410`).
- Blocs numérotés `Block` : « 01 Ce qui y arrive », « 02 Confidentialité et revue », « 03 Rangement » (`:427-475`). Options `button.vx-opt aria-pressed` (`:539`), interrupteurs `button.switch role="switch" aria-label=…` (`:662`), « Instantané git » (`Toggle`, `:…`).
- Champs : « Dossier d'arrivée » et « Dossier d'archives » (`input` avec `datalist`, `:689-691`) ; couleur `label.vx-color` title « Couleur dans le graphe » (`:707`) ; « Type par défaut <dossier> » (`:715`) ; « Nouveau dossier » (`:733`) ; « Nouveau type de note » (`:844`).
- Barre de sauvegarde `div.vx-savebar role="status"` : « Modifications non enregistrées », `button.btn-ghost` « Annuler », `button.btn-primary` « Enregistrer ⌘S » (`:187-190`).
- Panneaux de fin de page (titres exacts) : « Dépôts sans destination » (`:569`, bouton « Rendre par défaut » via `role("default", true)`, `:577`), « Dossiers suivis » (`:586`), « Règles d'aiguillage » (`:606`), « Sessions d'agents » (`:625`), « Préférences repérées » (`:632`).
- Rapport qualité `div.vx-lint` (`:879`) : bouton `aria-label="Fermer le rapport"` « Fermer » ; texte « N notes · N point(s) à reprendre » ou « rien à reprendre ».
- Non lu : messages d'erreur et états vides du détail (les pistes sont `Empty` et `Block`, à relire si besoin).

### 3.11 Réglages (id `settings`, onglet « Général ») — `features/settings/Settings.tsx`
- Panneau « Apparence » (`:24`) :
  - `button.switch role="switch" aria-checked aria-label="Fond ASCII animé"` → `setAscii` (`:31`).
  - `div.segmented role="group" aria-label="Teinte de la gravure"` : boutons `aria-pressed` pour les teintes (libellés « Thème », « Nuit », « Sépia », « Améthyste », « Ocre », voir `features/search/Search.tsx:20-25`) → `pickTint` (`:38-40`).
- Panneau « Configuration guidée » (`:48`) : texte « Refaire le questionnaire » ; `button.btn` « Lancer ✦ » → `go("onboarding")` (`:54`).
- Panneau « Profil (TOML, avancé) » (`:60`) : `button.btn.btn-sm.btn-primary` « Valider et enregistrer » → `saveProfile(toml)`, toast « Profil enregistré et validé » ou message d'erreur (`:62-…`). `textarea.code aria-label="Profil TOML"` (`:76`).

### 3.12 Machine (onglet de Réglages, id `machine`) — `features/machine/Machine.tsx`, `model.ts`
- Panneaux : « Instrument » (`:110`, sonde toutes les `POLL_MS`), « Profil de régulation » (`:181`, `div.mc-modes role="radiogroup" aria-label="Profil de régulation"`, libellés **« Performance »**, **« Équilibré »**, **« Silencieux »** (`machine/model.ts:94-96`)), « Bridage appliqué » (`:208`).
- Jauge `figure.mc-gauge` `aria-label="Charge CPU lissée : N %"` ou « Charge CPU inconnue ».
- Historique `span.dots role="img"` « Historique de la charge CPU, N échantillons ».
- États thermiques (`model.ts:79-83`) : « Nominal », « Correct », « Élevé », « Critique », « Inconnu ». Modes de bridage (`model.ts:87-90`) : « Plein régime », « Réduit », « Minimal », « En pause ».
- Erreur : `p.hint role="alert"` « Sonde indisponible : … » (`:108`).

### 3.13 Sécurité (onglet de Réglages, id `audit`) — `features/audit/Audit.tsx`
- Pas de bouton. Panneaux : « Garanties » (`:17`, six `li` dont l'un dépend de la mise à jour automatique), « Hôtes autorisés » (`:27`, vide : « Aucun : l'app ne peut contacter aucun hôte. », `:37`), « Journal des sorties réseau (N) » (`:40`, vide : « Aucune sortie réseau enregistrée. », `:41`).
- Données : `status.allowed_hosts` (mock : `anthropic https://api.anthropic.com:443`, `ollama http://127.0.0.1:11434`, `ipc/mock.ts:111-112`) et `b.audit(limit)`.

### 3.14 Configuration guidée (id `onboarding`, caché) — `features/onboarding/Onboarding.tsx`
- Affiché aussi automatiquement au premier lancement (`App.tsx:206`, quand aucun coffre). En navigateur, le backend simulé a 3 coffres (`ipc/mock.ts:111`), donc il faut forcer l'écran `onboarding` via `localStorage` ou la palette / Réglages.
- Questions (`ipc/mock-questionnaire.ts`) : `vault_path`, `usage`, `structure`, `llm_mode`, `api_provider`, `agent_choice`, `local_model`, `sensitivity`, `automation`, `file_types`, `watch_dir`, `language`, `budget`, `custom_needs` (lignes 8-139). Types : choix unique/multiple, texte, chemin, nombre.
- Options : `label` `input type=radio|checkbox` (`Onboarding.tsx:331-332`), `textarea.onb-input` (`:350`), `input` texte/chemin/nombre (`:356-365`, placeholders « ~/Obsidian/MonCoffre », « 0 », « Ta réponse… »).
- Boutons : `button.btn.btn-ghost.btn-lg` « ← Retour » (`:372-373`) ; `button.btn.btn-primary.btn-lg` libellé dynamique « Enregistrement… » / « Terminer » / « Passer → » / « Continuer → » (`:376-377`).
- Écran final : eyebrow « Configuration terminée », `h1` « C'est prêt. » (`:230`), boutons `button.onb-step` « Par où commencer » → `go(…)` (`:241`), bouton `btn-primary` autofocus → `go("home")` (`:262`).
- Non lu : aperçu latéral `aside.onb-profile` (`:106`) et logique de questions (`onboarding/view.ts`, `flow.ts`).

---

## 4. Modales, tiroirs, menus, pop-ups

| Élément | Déclencheur | Fermeture | Focus |
|---|---|---|---|
| Palette ⌘K (`Palette.tsx`) | ⌘K, bouton « Rechercher ⌘K » | Échap, clic sur le fond, exécution d'une entrée | `autoFocus` sur l'input, pas de piège |
| Inspecteur de note du cortex (`Cortex.tsx:242`) | bouton « OUVRIR » (`cx-primary`), touche I, clic sur un nœud | bouton « Fermer le détail », touche Échap, re-clic « FERMER » | `aria-hidden` quand fermé, `tabIndex` géré |
| Assistant « Ajouter un modèle » (`AddWizard.tsx:88`) | « Ajouter un modèle » | « Fermer » (`:186`), « ← Retour » (étape 1), `onClose` | Non vérifié |
| Ajout de coffre (`Vaults.tsx:233`) | « Ajouter » (`:116`) | « Annuler » (`:244`) | `autoFocus` sur le champ de chemin (`:257`) |
| Rapport qualité (`Vaults.tsx:879`) | « Rapport qualité » | bouton « Fermer le rapport » | non précisé |
| Confirmation de purge (`Queue.tsx:116`, `History.tsx:145`) | « Purger » | « Annuler » (inline, pas de modale) | non géré |
| Diff `div.diff` | clic sur un fichier (Historique) ou « Voir ce qui est parti » | même bouton ou re-clic | — |
| Toasts (`Live.tsx:41`) | événements | disparition après 4,5 s | `role="status"` |

Non trouvé : aucune modale en `<dialog>`, aucun `focus trap`. Les `role="alertdialog"` sont des blocs inline.

---

## 5. Appels backend (`ipc/api.ts`, interface `Backend` l.200-261) et événements

Méthodes appelées par écran (liste non exhaustive des appels vérifiés) :

- **Store** (`store.tsx`) : `status()`, `listJobs(undefined, 300)`, `onEvent()`, `setPause` (raccourci ⌘⇧P et bouton Pause).
- **Palette** : `setPause`, `undoHours(1)`, `garden(id)`, `refresh`.
- **Accueil** : `Cortex` lit `status.vaults` et `jobs` en Tauri, `MOCK_CORTEX` en navigateur (`Dashboard.tsx:43`). `setPause` via Drop.
- **Recherche** : `searchNotes(text, only?, 40)`, `openNote(vault, path)`, `reindexNotes()`.
- **Déposer** : `submitPaths(paths, vault?)`, `submitText(title, text, vault?)`, `setPause(global, false)`, `status` pour la liste des coffres (`Drop.tsx`, appels exacts non relus ligne à ligne).
- **À réviser** : `preview`, `planOf`, `promptOf`, `approve(job, plan?)`, `sendToInbox`, `reject`.
- **En cours** : `retry`, `setPriority(job, priority+10)`, `cancel`, `purge`.
- **Historique** : `history(50)`, `historyDiff(job, path)`, `openInObsidian(job, path)`, `undoJob`, `undoHours(h)`, `purge`.
- **Sources** : `setPause({scope:"source", id}, …)`, `saveProfileJson` (sauvegarde du profil).
- **Aiguillage** : `saveProfileJson`, `routeTest(name, content)` (Simuler), `explainRoute` (non vérifié).
- **Modèles** : `detectLlms()`, `setSecret`, `deleteSecret`, `testProvider(id)`, `toggleProvider(id, enabled)`, `setPause`, `recentUsage`.
- **Coffres** : `vaultsHealth()`, `detectVaults(path)`, `addVaults`, `renameVault`, `removeVault`, `lint(vault)`, `garden(vault)`, `saveProfileJson`.
- **Réglages** : `getProfile`, `saveProfile(toml)`, `profileJson`, `setThermalMode` (Machine), `thermalStatus()`, `audit(limit)` (Sécurité).
- **Onboarding** : `questionnaire()`, `finishOnboarding(answers)`.

Événements écoutés (`store.tsx:60-86`) : `job_updated` (toasts « Échec », « Appliqué », « À revoir », éclosion graphique), `usage_recorded` (débit tokens/s), `pause_changed` (toast + refresh), `egress` (toast si refus réseau), `log` (toast). Canal Tauri : `vk-event` (`api.ts:329`).

---

## 6. États vides, erreurs, chargement (textes exacts)

| Écran | Vide | Erreur / chargement |
|---|---|---|
| Accueil | « Rien en cours. Déposer un fichier ou suivre un dossier. » ; journal : « Le journal se remplit au fil des événements. » | « … » pendant chargement ; `cx-wait` ; « Cortex indisponible » |
| Rechercher | « Que cherches-tu dans tes coffres ? » (titre d'accueil) | `aria-live`, `error` affiché dans le tour ; « ◌ » pendant `busy` |
| Déposer | « Rien de déposé pour l'instant. Glisse un fichier pour le voir avancer ici, étape par étape. » | bandeau « Ingestion en pause. » ; erreur via toast |
| À réviser | « Rien à revoir. Les plans en attente apparaîtront ici. » | — |
| En cours | « Rien en cours… » ou « Aucun job dans cet état. » | — |
| Historique | « Aucun résultat pour l'instant : les jobs terminés apparaîtront ici. » | « Le fichier a été modifié depuis l'écriture. » |
| Sources | « Aucun dossier surveillé. Le glisser-déposer reste disponible. » | — |
| Aiguillage | « Aucune règle : tout passe par le classement automatique. » ; « Aucune route : … » | — |
| Modèles | « Aucun modèle configuré » ; « Aucun modèle installé… » ; « Aucun agent connu… » | « Sonde… » ; `p.wiz-err role="alert"` |
| Coffres | non trouvé | Toast d'erreur sur `load()` (`Vaults.tsx:74`) |
| Réglages | — | Toast d'erreur sur sauvegarde du profil |
| Machine | — | « Sonde indisponible : … » (`role="alert"`) |
| Sécurité | « Aucun : l'app ne peut contacter aucun hôte. » ; « Aucune sortie réseau enregistrée. » | — |
| Splash | — | « lent… » après 2,5 s, sortie forcée à 8 s |
| Palette | « Aucun résultat » | — |
| Ticker | « veille · … » ou « connexion au cœur… » | — |

---

## 7. Choix du backend simulé

- **Point de décision unique** : `ipc/api.ts:324-334`, `api()`. Si `isTauri()` (`api.ts:320-322`, présence de `__TAURI_INTERNALS__` dans `window`), backend réel ; sinon `mockBackend()` (`api.ts:331`).
- **Aucune variable d'environnement** dans `src` (recherche `import.meta.env` : aucun résultat). **Aucun paramètre d'URL** (`location.search`, `URLSearchParams` : aucun). Pas de `scenario`.
- `mock.ts` : `mockBackend()` (`mock.ts:36`) construit des jobs de démonstration (`mock.ts:38-43`, « algebre-chap3.pdf », « facture-edf.pdf », « notes-reunion.md », « scan.png »), un profil à 3 coffres (`etude`/ULBVault, `perso`, `dev`, `mock.ts:45-60`) et un statut (`mock.ts:102-114`). Les données sont donc **toujours présentes** en navigateur : l'écran de premier lancement ne s'affiche pas par défaut.
- `mock-cortex.ts:482` `MOCK_CORTEX` : utilisé seulement par `Dashboard.tsx:3,43`.
- `mockSearch.ts` : `mockSearch(query, vault, limit)` (`:49`) et `MOCK_NOTE_COUNT` (`:70`), utilisés par `mock.ts:14,269,272`.
- `mock-questionnaire.ts` : `MOCK_QUESTIONNAIRE` (`:6`), utilisé par `mock.ts:6,115`. Un test (`mock-questionnaire.test.ts`) vérifie la copie.
- `mock.ts:294` `MOCK_HISTORY` : historique statique, utilisé par `history()` (`mock.ts:170`).
- Pour un scénario « premier lancement » en navigateur, il faudrait soit vider `status.vaults` dans `mockBackend`, soit ajouter un paramètre (non présent aujourd'hui). Les états d'erreur ne sont pas simulés (pas de scénario d'échec).

Persistance navigateur (clés `localStorage` utiles pour un script Playwright) :
- `vk.screen` (JSON, ex. `"queue"`), `vk.ascii` (booléen JSON), `vk.side.collapsed`, `vk.nav.folded` (tableau JSON), `vk.search.recent` (tableau), `vk.search.tint`, `vk.panel.*`. `vk.theme` est supprimé au démarrage (`main.tsx:10`).

---

## Points d'attention pour Playwright

1. Pas d'URL par écran : pour atteindre un écran, cliquer `nav` (`getByRole('button', {name: 'Historique'})` par exemple) ou définir `vk.screen` dans le stockage puis recharger.
2. Le splash (`role=progressbar`, aria-label « Démarrage de Vault Keeper ») peut intercepter les clics jusqu'à sa sortie (≈ 1,1 s à 1,5 s, plus garde-fou de 8 s). Attendre sa disparition ou `prefers-reduced-motion: reduce`.
3. Les noms « Pause » / « Reprendre » changent selon l'état : préférer `getByRole('button', {name: /Pause|Reprendre/})`.
4. Le cortex Accueil est WebGL et chargé en différé : attendre `.cx` ou `aria-label` contenant « Cortex de tes coffres » avant d'interagir.
5. Les confirmations de purge sont inline (`role="alertdialog"`) : pas de modale à fermer.
6. Les états « saisie » sont `textarea` (Rechercher, Déposer) et `input` ; la recherche utilise `textarea#search-q`.
7. Éléments à nom accessible fragile : boutons icône sans texte (« Prioriser », « Monter », « Descendre », « Renommer », « Fermer le détail ») — tous ont un `aria-label`.

## Limites de cette inventaire

- Non lu en détail : `features/vaults/Vaults.tsx` (sauf sections repérées), `features/onboarding/view.ts` et `flow.ts`, `features/llm/KeyInput.tsx` (partiel), `features/routing/Destinations.tsx` (boutons « Supprimer » et « Monter »), `components/ui.tsx` (`Panel`, `Empty`), `ascii/` (fond animé), `features/search/Search.tsx` au-delà de la ligne 280 (`TurnView`, libellés exacts « Copier le lien »).
- Pas de vérification à l'exécution : les textes sont ceux du code source ; certains libellés conditionnels (ex. filtre « Tous ») sont à confirmer dans le rendu.
- Aucun fichier du dépôt modifié.
