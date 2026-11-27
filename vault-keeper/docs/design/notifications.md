# Notifications et erreurs — conception

Statut : proposé · 2026-11-27 · Périmètre : UI (`app/ui`), `vk-queue`, `vk-types`, `vk-engine`, `src-tauri`.
Lié : la correction de la cause des échecs PDF (rasterisation hayro + tesseract) est traitée ailleurs ;
ce document traite **la façon dont les échecs sont montrés, regroupés et retirés**.

> « Quand il y a beaucoup d'erreurs ça devient illisible, on ne peut même pas les retirer. »

## 1. Constat

Mesuré sur la démo (1440×900, ~1 350 jobs, 200+ échecs) et dans le code :

| Où | Problème | Cause dans le code |
|---|---|---|
| Fil « Activité » (Accueil) | Jusqu'à **8 lignes rouges identiques** (`tesseract : Error in pixReadStream…`), chemin absolu en clair, coupé au milieu | `Dashboard.tsx` : `jobs.slice(0, 8)` + `.hm-err` affiche `last_error` brut |
| Compteur « N en échec » | Faux : compte les échecs **parmi les 300 jobs chargés** (« 70 » affiché pour 208 réels) ; pas cliquable vers les échecs | `Dashboard.tsx:35`, `store.tsx:46` (`listJobs(undefined, 300)`) |
| Barre d'état | Défile des erreurs tronquées (`Échec : Cours1.pdf — tesseract : Error in pixRea…`) ; illisible, pas d'action | `Live.tsx` `Ticker` (14 entrées du `feed`) ; texte fabriqué `store.tsx:68` |
| Toasts | Un toast par échec, 3 max, 4,5 s : une rafale de 200 échecs = 200 toasts qui se chassent | `Live.tsx` `Toasts`, `store.tsx:68` |
| Journal | Mélange infos et échecs ; plafonné à 200 en mémoire, perdu au redémarrage | `store.tsx:41` |
| Notification système | « Échec : X » au plus 1 / 30 s : les 199 suivants sont **silencieusement perdus** | `src-tauri/src/lib.rs` `bridge_events` |
| Retirer | **Impossible** : aucune notion d'acquittement nulle part (UI, IPC, SQLite) | — |

Conséquence : le signal utile (« un seul problème, l'OCR des PDF, touche 204 fichiers ») est noyé dans
208 occurrences brutes, et l'utilisateur ne peut ni comprendre ni faire taire.

## 2. Pistes

| | A. Fil regroupé sur place | B. Centre de notifications (tiroir) | C. Écran « Incidents » |
|---|---|---|---|
| Principe | Le fil Activité et la barre d'état regroupent par signature, avec × par ligne | Tiroir à droite ouvert par un compteur de la barre du haut / la barre d'état ; groupes dépliables, actions en masse | Nouvel écran dans la barre latérale, tableau des échecs filtrable |
| + | Peu de code ; reste dans l'Accueil | Accessible de **partout** ; place pour le détail replié, les actions en masse, les filtres ; ne casse pas la scène du cortex | Place illimitée ; tri, recherche |
| − | 332 px de large : pas de place pour détail + actions ; les erreurs n'existent que sur l'Accueil | Un composant de plus (focus, Échap, superposition) | Un écran de plus dans une navigation déjà riche ; doublonne Historique/En cours ; il faut *aller* voir |
| Retirer en masse | Maladroit | Naturel (par groupe, tout) | Naturel |

**Retenue : B, complétée par la sobriété de A** — le tiroir est le seul endroit où les erreurs
sont détaillées ; l'Accueil, la barre d'état et les toasts ne font plus que **résumer et ouvrir le
tiroir**. C est écartée : un échec n'est pas un lieu où l'on navigue mais une alerte qu'on traite puis
qu'on efface ; l'Historique reste la trace complète (les échecs effacés y restent visibles).

## 3. Conception retenue

### 3.1 Modèle

- **Notification** : soit un job `failed` non acquitté (persistant, source = SQLite), soit un
  événement de session `warn`/`error` non lié à un job (`log`, `egress` refusé, budget, pause ;
  en mémoire, perdu au redémarrage — voulu).
- **Signature** : clé de regroupement calculée par `classify(last_error)` : règle connue → clé
  `rule:<id>` ; sinon `raw:<message normalisé>`.
- **Groupe** : notifications de même signature. Libellé humain, cause probable, actions, compte,
  date la plus récente, nombre de non lues.
- **États** d'une notification : *nouvelle* → *lue* → *effacée*. « Lue » est un **horizon**
  (`seen_at`, une date) ; « effacée » est un acquittement par job (`acked_at`).

### 3.2 Normalisation et règles connues

`normalize(msg)` (avant le repli générique) : minuscules ; retire URLs, chemins absolus
(`/…`, `~/…`, `C:\…`), noms de fichiers (`mot.ext`), contenu entre « » ou guillemets, hex ≥ 8,
nombres (y compris `os error 61`, `429`, `120 s`) → `#` ; espaces fusionnés ; 120 caractères max.
Les règles sont testées **dans l'ordre** sur le message brut (la 1ʳᵉ qui correspond gagne).

| id | Motif (regex, `i`) | Titre (groupe) | Cause probable | Actions |
|---|---|---|---|---|
| `ocr_pdf` | `pixReadStream\|Pdf reading is not supported\|Leptonica` | OCR impossible | L'OCR ne sait pas lire un PDF directement ; les pages doivent d'abord être converties en images. Corrigé dans une prochaine version. | Relancer · Effacer |
| `pdf_broken` | `cross reference\|xref\|invalid start value\|PDF illisible` | PDF illisible | Le fichier est endommagé ou mal exporté. Ré-exporte-le puis redépose-le. | Effacer |
| `pdf_locked` | `chiffré\|mot de passe requis\|encrypted` | PDF protégé | Le PDF demande un mot de passe. Retire la protection puis redépose-le. | Effacer |
| `tag_invalid` | `tag avec caractères interdits\|tag trop long\|trop de tags\|tag non autorisé` | Tag refusé | Le modèle a proposé un tag invalide pour le coffre. Une relance suffit souvent. | Relancer · Effacer |
| `budget` | `budget épuisé\|quota mensuel\|budget` | Budget atteint | Le plafond de dépense du fournisseur est atteint. | Ouvrir Modèles · Relancer · Effacer |
| `rate_limit` | `\b429\b\|rate.?limit\|too many requests` | Fournisseur saturé | Trop de requêtes en peu de temps ; réessaie dans quelques minutes. | Relancer · Effacer |
| `provider_down` | `connexion refusée\|connection refused\|injoignable\|timeout\|délai dépassé\|os error 61` | Fournisseur injoignable | Le modèle (Ollama ou API) n'a pas répondu. Vérifie qu'il est lancé ou en ligne. | Ouvrir Modèles · Relancer · Effacer |
| `llm_output` | `sortie LLM invalide\|réponse du modèle invalide\|JSON attendu` | Réponse du modèle inexploitable | Le modèle a répondu dans un format inattendu. | Relancer · Effacer |
| `too_long` | `contexte trop long` | Document trop long | Le document dépasse la fenêtre du modèle. Choisis un modèle plus large dans Modèles. | Ouvrir Modèles · Effacer |
| `vault_missing` | `coffre .*introuvable\|coffre inconnu` | Coffre introuvable | Le dossier du coffre a été déplacé, renommé ou n'est pas monté. | Ouvrir Coffres · Relancer · Effacer |
| `file_missing` | `no such file\|os error 2\b\|fichier introuvable` | Fichier introuvable | Le fichier a été déplacé ou supprimé après le dépôt. | Effacer |
| `permission` | `permission refusée\|os error 13\|operation not permitted` | Lecture refusée par macOS | Accorde l'accès complet au disque à Vault Keeper (Réglages Système › Confidentialité et sécurité), puis relance. | Relancer · Effacer |
| `conflict` | `modifié depuis la planification\|a changé depuis la planification` | Note modifiée entre-temps | La note cible a changé depuis la préparation. | Relancer · Effacer |
| `security` | `jail\|dossier non autorisé\|sensibilité\|réseau refusé\|politique` | Bloqué par une règle | Une règle de sécurité a refusé l'opération (jamais relancée automatiquement). | Ouvrir Aiguillage · Effacer |
| `disk_full` | `no space left\|disque plein\|os error 28` | Disque plein | Libère de l'espace puis relance. | Relancer · Effacer |
| *(repli)* | — | Erreur inattendue | Premier segment du message, sans chemin, coupé au mot (≤ 80 car.). | Relancer · Effacer |

Remarques : `ocr_pdf` est **avant** `file_missing` (le message Leptonica contient « image file not
found »). Aucune action système impossible depuis l'app : la cause *dit* quoi faire (permission,
disque), il n'y a pas de bouton. Le verbe **« Effacer »** remplace « Ignorer », réservé à l'état
`skipped` (« ignoré ») : pas d'ambiguïté.

### 3.3 Centre de notifications (tiroir)

Déclencheurs : compteur de la barre du haut (`[208]` à gauche de « Rechercher »), segment de la
barre d'état, ligne de synthèse de l'Accueil, bouton « Voir » des toasts, raccourci **⌘⇧N**.
Tiroir à droite, 440 px (100 % sous 720 px), au-dessus de la scène, fond `--bg-raised`, filet
`--shell-line`, sans voile opaque (l'Accueil reste lisible derrière, `--scrim` léger).

Groupes repliés (état par défaut) :

```
┌─ NOTIFICATIONS ───────────────────────────────── 208 · 12 nouvelles ─ [×] ┐
│  [ Tout 211 ]  Erreurs 208   Infos 3                                      │
│  Tout marquer comme lu · Tout effacer                                     │
│ ───────────────────────────────────────────────────────────────────────── │
│ ▸ ● OCR impossible                                ×204   il y a 2 min    │
│     PDF · etude · Cours12.pdf, Cours3 (6).pdf, +202                       │
│     [ Relancer les 204 ]  [ Effacer le groupe ]                           │
│ ▸   PDF illisible                                   ×4   11:02           │
│     PDF · etude · Cours10.pdf, +3                                         │
│ ▸   Budget atteint                                   ×1   10:48  (info)  │
│ ───────────────────────────────────────────────────────────────────────── │
│  • • •  208 échecs conservés dans l'Historique après effacement            │
└───────────────────────────────────────────────────────────────────────────┘
```

Groupe déplié (Entrée ou clic sur l'en-tête) ; 50 lignes puis pagination :

```
│ ▾ ● OCR impossible                                ×204   il y a 2 min    │
│     L'OCR ne sait pas lire un PDF directement ; les pages doivent d'abord │
│     être converties en images. Corrigé dans une prochaine version.        │
│     [ Relancer les 204 ]  [ Effacer le groupe ]                           │
│   ┊ ● Cours12.pdf · etude                       11:04   [↻] [×]          │
│   ┊   ▸ Détail technique                                                  │
│   ┊ ● Cours3 (6).pdf · etude                    11:03   [↻] [×]          │
│   ┊   ▾ Détail technique                                     [ Copier ]   │
│   ┊     /Users/…/ULB - Q1/Cours3 (6).pdf                                  │
│   ┊     tesseract : Error in pixReadStream: Pdf reading is not            │
│   ┊     supported Leptonica Error in pixRead: pix not read: …             │
│   ┊     [ Voir dans l'Historique ]                                        │
│   ┊ … 48 autres                                                           │
│   ┊ [ Afficher 50 de plus ]   (50 sur 204)                                │
```

- `●` violet (`--signal`) = nouvelle ; la ligne porte aussi `aria-label="… nouvelle"` (pas de couleur seule).
- Fichier : `shortPath()` → `Cours12.pdf · etude` ; chemin complet seulement dans le détail, mono, retour à la ligne (`overflow-wrap: anywhere`), jamais tronqué au milieu.
- `[↻]` = « Relancer », `[×]` = « Effacer » (icônes avec `aria-label` et `title`).
- Détail technique : `<pre>` mono `--fg-muted`, message **complet** + chemin, bouton « Copier » (`navigator.clipboard.writeText`, retour « Copié »).
- Sous-titre du groupe : famille (extension commune → « PDF », sinon « fichiers ») · coffre(s) · 2 noms + « +N ».
- Ordre : groupes avec nouvelles d'abord, puis par date la plus récente ; dans un groupe, par date décroissante.
- Vide : `• • •  Rien à signaler. Les échecs effacés restent dans l'Historique.`

### 3.4 Retirer, lire, annuler

| Action | Portée | Effet | Persistance |
|---|---|---|---|
| « Effacer » `[×]` | 1 notification | Disparaît du tiroir et des compteurs | `acked_at` (job) / mémoire (session) |
| « Effacer le groupe » | groupe (y compris lignes non chargées du groupe) | idem | idem |
| « Tout effacer » | filtre courant | idem | idem |
| « Tout marquer comme lu » | tout | Retire les `●`, remet le compteur « nouvelles » à 0 | `seen_at` (meta) |
| Fermer le tiroir | tout ce qui était visible à l'ouverture | Marqué lu (horizon = instant d'ouverture) | `seen_at` |
| « Relancer » / « Relancer les N » | 1 / groupe | `retry` ; la ligne disparaît (le job quitte `failed`) | état du job |

Annulation : tout effacement affiche un toast **6 s** « 204 notifications effacées · Annuler »
(« 1 notification effacée · Annuler » au singulier) ; « Annuler » (ou ⌘Z tant que le toast est
visible) restaure. Relance en masse : toast « 204 relances lancées » ; en cas de refus partiel
« 200 relancées · 4 refusées (fichiers purgés) ». Pas d'annulation de la relance (inutile : le job
repart en file, il peut être annulé depuis « En cours »).

Un job effacé qui échoue **de nouveau** (après relance) redevient une notification nouvelle.

### 3.5 Toasts

- **Rafale** : les échecs de même signature arrivés à moins de 2 s d'un toast visible le
  complètent au lieu d'en créer un : `⨯ 12 échecs · OCR impossible   [ Voir ]`.
- Maximum **3** toasts ; au-delà, le 3ᵉ devient `+ 9 autres notifications   [ Voir ]`.
- Durée 5 s, prolongée tant que la souris ou le focus est dessus ; × pour fermer.
- **Jamais** pour : un job déjà `failed` avant l'événement (ré-émission par `set_priority`, etc.),
  un job acquitté, les niveaux `info` (comme aujourd'hui).
- « Voir » ouvre le tiroir sur le groupe, déplié.

```
┌────────────────────────────────────────────┐
│ ⨯  12 échecs · OCR impossible              │
│    Cours12.pdf, Cours3 (6).pdf, +10   Voir │
└────────────────────────────────────────────┘
```

### 3.6 Barre d'état (pied)

Un **segment fixe à gauche**, hors défilement, puis le journal *info* qui défile comme avant
(sans aucun échec) :

```
 [⨯ 208 échecs · voir]  · 13:48 Index de recherche mis à jour (12 notes) · 13:48 Jardinage du …
```

Segment = `<button>` (« 208 échecs · voir », « 1 échec · voir », absent si 0), couleur `--danger`
+ glyphe `⨯` (forme, pas seulement couleur). `prefers-reduced-motion` : le défilement s'arrête et
seule la dernière entrée s'affiche.

### 3.7 Accueil

Le fil « Activité » n'affiche plus que le **travail en cours** (`queued`, `running`,
`needs_review`, `waiting_budget`), et en tête, s'il y a des échecs non effacés, **une** ligne :

```
 ACTIVITÉ                                            • 91 en route
 ⨯ 208 échecs à traiter                                        voir ›
   OCR impossible ×204 · PDF illisible ×4
 ● Cours3 (6).pdf
   en cours · etude · plan
```

Ligne non tronquée (retour à la ligne), bouton entier cliquable → tiroir. Le stat « Appliqués
aujourd'hui » garde « 208 en échec » mais devient un lien qui ouvre le tiroir (filtre Erreurs) ;
le nombre vient de `Status.failed_unacked`, pas des jobs chargés. Le « Journal » n'affiche plus les
échecs (ils sont dans la synthèse).

### 3.8 Notification système

`bridge_events` cumule les échecs supprimés par la limite de 30 s et les annonce au prochain envoi :
« Échec : Cours1.pdf (+11 autres) ». Plus aucun échec perdu sans trace.

### 3.9 Accessibilité

- Tiroir : `role="dialog"`, `aria-modal="false"`, `aria-labelledby` sur le titre ; focus initial sur
  le premier filtre ; **Échap** ferme et rend le focus au déclencheur (référence conservée) ;
  Tab circule dans le tiroir (piège de focus léger, comme la palette).
- Liste des groupes : `role="tree"`-like évité ; en-têtes de groupe = `<button aria-expanded>`,
  **↑/↓** passent d'en-tête en en-tête (roving tabindex), **Entrée/Espace** déplie, **→/←**
  déplient/replient, **Suppr** efface l'élément focalisé (avec toast d'annulation).
- Filtres : `role="tablist"` / `tab` avec `aria-selected`, ←/→.
- Toasts et compteurs : `aria-live="polite"` (déjà en place pour les toasts) ; le segment de la
  barre d'état et le compteur du haut sont annoncés via une **seule** région `polite` mise à jour
  au plus toutes les 5 s (pas d'annonce par échec).
- Contraste : `--danger` `#f87171` sur `--bg-panel` `#121212` ≈ 6,8:1 (AA, y compris petit texte) ;
  sur `--bg-raised` `#161616` ≈ 6,5:1. Les états sont toujours doublés par un glyphe (`⨯`, `●`) et
  un texte.
- `prefers-reduced-motion: reduce` : tiroir sans glissement (apparition simple), toasts sans
  ressort, ticker figé.

### 3.10 Microcopie (exacte)

| Clé | Texte |
|---|---|
| Titre tiroir | `Notifications` |
| Compteur en-tête | `{total} · {n} nouvelle(s)` → `208 · 12 nouvelles` / `208` si 0 nouvelle |
| Filtres | `Tout` · `Erreurs` · `Infos` (+ compte) |
| Actions globales | `Tout marquer comme lu` · `Tout effacer` |
| Actions groupe | `Relancer les {n}` (`Relancer` si 1) · `Effacer le groupe` |
| Actions ligne | `Relancer` · `Effacer` · `Détail technique` · `Copier` / `Copié` · `Voir dans l'Historique` |
| Pagination | `Afficher 50 de plus` · `({k} sur {n})` |
| Liens règles | `Ouvrir Modèles` · `Ouvrir Coffres` · `Ouvrir Aiguillage` |
| Toast rafale | `{n} échecs · {titre}` / `Échec · {titre}` ; bouton `Voir` |
| Toast débordement | `+ {n} autres notifications` |
| Toast effacement | `{n} notifications effacées · Annuler` / `1 notification effacée · Annuler` |
| Toast relance | `{n} relances lancées` / `{ok} relancées · {ko} refusées` |
| Erreur IPC | `Impossible d'effacer : {raison}` / `Impossible de relancer : {raison}` |
| Barre d'état | `{n} échecs · voir` / `1 échec · voir` |
| Accueil | `{n} échecs à traiter` + `{titre} ×{k} · …` (3 groupes max, puis `· +{g} autres`) ; `voir` |
| Bouton haut | `aria-label="Notifications : {n} à traiter, {m} nouvelles"`, `title="Notifications (⌘⇧N)"` |
| Vide | `Rien à signaler. Les échecs effacés restent dans l'Historique.` |
| > 2000 échecs | `Les 2000 plus récents sur {n}.` |

## 4. Persistance — décision

La proposition (colonne `acked_at` sur `jobs`) est **validée, avec quatre corrections** :

1. **`acked_at TEXT NULL` sur `jobs`**, migration idempotente dans `Queue::init` : si
   `PRAGMA table_info(jobs)` ne contient pas `acked_at` → `ALTER TABLE jobs ADD COLUMN acked_at TEXT` ;
   `SCHEMA_VERSION` passe à 2 et `meta.schema` est **réécrit** à 2 (aujourd'hui `Some(_) => {}` ne le
   met jamais à jour). Index partiel : `CREATE INDEX IF NOT EXISTS jobs_failed_open ON jobs(updated_at DESC) WHERE state='failed' AND acked_at IS NULL`.
2. **La remise à NULL se fait dans `Queue::update` et `update_unless_cancelled`, pas seulement dans
   `retry`** : `acked_at = CASE WHEN ?2 = 'failed' THEN acked_at ELSE NULL END`. Tout job qui quitte
   `failed` (retry, re-soumission, réparation future, relance en masse de l'autre session) perd son
   acquittement ; un nouvel échec renotifie donc toujours. Un seul endroit, aucun oubli possible.
   `update()` n'écrit jamais `acked_at` depuis la struct (le pipeline ne peut pas l'écraser).
3. **`ack_jobs` n'agit que sur `state = 'failed'`** (`UPDATE … WHERE id IN (…) AND state='failed'`),
   renvoie le nombre de lignes touchées ; `acked=false` remet NULL (annulation). Pas d'acquittement
   pour `needs_review`/`waiting_budget` : ce sont des appels à l'action qui ont leurs écrans.
4. **Le tiroir ne charge pas `list_jobs("failed", 2000)`** : des échecs déjà acquittés pourraient
   évincer les non acquittés de la limite. Nouvelle requête dédiée `list_open_failures(limit)`
   (`failed AND acked_at IS NULL ORDER BY updated_at DESC`, max 2000).

En plus : l'horizon « lu » est **une ligne `meta('notif_seen_at')`** (date ISO), pas une colonne :
« Tout marquer comme lu » coûte O(1). `Status` expose `failed_open` (non acquittés),
`failed_unseen` (non acquittés avec `updated_at > notif_seen_at`) et `notif_seen_at`.
Les notifications de session (log/egress/pause) restent en mémoire, effacement local.
Comparaison des dates : chaînes ISO UTC de `now_iso()` comparées lexicographiquement (même format).

## 5. Spécification d'implémentation

### 5.1 Rust

**`crates/vk-queue/src/lib.rs`**
```rust
pub const SCHEMA_VERSION: i64 = 2;
fn migrate(conn: &Connection) -> VkResult<()>;           // ALTER si colonne absente + index + meta.schema=2
pub fn ack(&self, ids: &[JobId], acked: bool) -> VkResult<usize>;   // transaction, WHERE state='failed'
pub fn list_open_failures(&self, limit: usize) -> VkResult<Vec<Job>>;
pub fn failure_counts(&self, seen_at: Option<&str>) -> VkResult<(u64, u64)>; // (open, unseen)
pub fn notif_seen_at(&self) -> VkResult<Option<String>>;
pub fn set_notif_seen_at(&self, at: &str) -> VkResult<()>;
```
`row_to_job` lit `acked_at` ; `update`/`update_unless_cancelled` : clause `CASE` ci-dessus ; `ack`
par paquets de 500 ids (limite de paramètres SQLite).

**`crates/vk-types/src/lib.rs`** : `Job.acked_at: Option<String>` (`#[serde(default)]`), commentaire
« acquittement de la notification d'échec ; NULL dès que le job quitte `failed` ».
Mettre à jour les constructions de `Job` (`vk-queue` insert, tests, mocks Rust).

**`crates/vk-engine/src/lib.rs`**
```rust
pub struct Status { …, pub failed_open: u64, pub failed_unseen: u64, pub notif_seen_at: Option<String> }
pub fn ack_jobs(&self, ids: &[JobId], acked: bool) -> VkResult<usize>; // ≤ 5000 ids, puis emit_job pour chacun (relu)
pub fn mark_notifications_seen(&self, at: Option<String>) -> VkResult<()>; // défaut now_iso()
```
`ack_jobs` émet `JobUpdated` (les autres fenêtres / la CLI `--follow` restent cohérentes) ; au-delà de
200 ids, émettre un seul `Log{level:"info", message:"{n} notifications effacées"}` à la place, puis
l'UI recharge (évite 2000 événements).

**`app/src-tauri/src/lib.rs`** : commandes `ack_jobs { ids: Vec<String>, acked: bool } -> usize`,
`list_open_failures { limit: Option<usize> } -> Vec<Job>` (défaut 2000, max 2000),
`mark_notifications_seen { at: Option<String> }`, ajoutées à `generate_handler!`.
`bridge_events` : compteur `suppressed` des échecs non notifiés, suffixe « (+N autres) ».

Puis `just gen-bindings` (jamais d'édition manuelle de `ipc/generated`).

### 5.2 IPC (`app/ui/src/ipc/api.ts`, `ipc/mock.ts`, backend de démo s'il existe)

```ts
ackJobs(ids: string[], acked: boolean): Promise<number>;
listOpenFailures(limit?: number): Promise<Job[]>;
markNotificationsSeen(at?: string): Promise<void>;
```
Mock : stocke `acked_at`, applique la même règle « NULL dès que `state !== "failed"` » dans sa
fonction de mise à jour, calcule `failed_open`/`failed_unseen` dans `status()`.

### 5.3 UI — `app/ui/src/features/notifications/`

| Fichier | Contenu |
|---|---|
| `signature.ts` | `RULES: readonly Rule[]` (table 3.2), `normalize(msg)`, `classify(msg): Classified`, `shortPath(job): string` |
| `group.ts` | `toNotice(job)`, `groupNotices(notices, seenAt): NoticeGroup[]`, `summarize(groups, max=3): string`, `family(items)` |
| `burst.ts` | `coalesce(toasts, incoming, now, windowMs=2000, max=3): Toast[]` (pur) |
| `NotificationsProvider.tsx` | état + actions (ci-dessous), abonnement `b.onEvent` (multi-abonnés déjà supportés) |
| `NotificationCenter.tsx` | tiroir, filtres, groupes, lignes, pagination |
| `NotificationBell.tsx` | compteur de la barre du haut |
| `notifications.css` | styles (tokens existants uniquement : `--danger`, `--signal`, `--font-mono`, `--bg-raised`, `--ring`) |

```ts
type RuleId = "ocr_pdf" | "pdf_broken" | … | "generic";
type ActionId = "retry" | "dismiss" | "open_models" | "open_vaults" | "open_routing";
interface Rule { id: RuleId; test: RegExp; title: string; cause: string; actions: ActionId[] }
interface Classified { rule: RuleId; key: string; title: string; cause: string; actions: ActionId[] }
interface Notice { id: string; jobId?: string; at: number; level: "error" | "warn" | "info";
  key: string; title: string; file?: string; vault?: string | null; path?: string; raw: string }
interface NoticeGroup { key: string; rule: RuleId; title: string; cause: string; actions: ActionId[];
  level: Notice["level"]; items: Notice[]; latest: number; unseen: number; family: string }
interface NotificationsCtx {
  groups: NoticeGroup[]; open: number; unseen: number; seenAt: number;
  centerOpen: boolean; openCenter(focusKey?: string): void; closeCenter(): void;
  dismiss(ids: string[]): Promise<void>; retry(ids: string[]): Promise<void>; markAllSeen(): Promise<void>;
}
```

Intégrations :
- `store.tsx` : **ne plus** pousser `Échec : …` dans `feed` ni appeler `toast` pour les échecs
  (garder `fxRipple("error")`) ; garder les autres entrées. `refresh` inchangé (300 jobs suffisent
  pour le cortex et le fil en cours).
- `App.tsx` : `<NotificationsProvider>` sous `VkProvider` ; `<NotificationBell>` dans `.top-dock`
  avant « Rechercher » ; `<NotificationCenter>` à côté de `<Toasts />` ; ⌘⇧N dans le `keydown` existant.
- `Live.tsx` : `Ticker` = segment fixe + `feed` filtré `level === "info" | "ok"` ; `Toasts` lit les
  toasts du provider (`coalesce`) + ceux du `feed` hors échecs, plafonné à 3, durée 5 s, pause au survol.
- `Dashboard.tsx` : `recent = activityOrder(jobs.filter(enCours)).slice(0, 8)` ; ligne de synthèse
  en tête du fil ; « N en échec » ← `status.failed_open`, cliquable ; suppression de `.hm-err` dans le fil.

### 5.4 Règles d'état

- **Chargement** : au montage, `listOpenFailures(2000)` → `Notice[]`. Ensuite, sur `job_updated` :
  entre dans `failed` (état précédent connu ≠ `failed`) et `acked_at` nul → ajout + candidat toast ;
  quitte `failed` ou `acked_at` non nul → retrait. **Réconciliation** : à chaque `status` (5 s), si
  `status.failed_open !== notices.length` (et < 2000) → rechargement silencieux.
- **Optimiste + annulation** : `dismiss(ids)` retire localement, appelle `ackJobs(ids, true)`
  immédiatement (pas de commit différé : robuste à un crash), affiche le toast « Annuler » 6 s ;
  « Annuler » → `ackJobs(ids, false)` + réinsertion locale (les items gardent leur statut lu/non lu
  via l'horizon). Échec IPC → rollback local + toast d'erreur. Notifications de session : local.
- **Relance de masse** : `retry(ids)` boucle sur `b.retry` avec **8 appels concurrents**, retrait
  optimiste, comptage ok/ko. Si une commande `retry_jobs` en masse arrive (autre session), la
  substituer dans cette seule fonction.
- **Lu** : à la fermeture du tiroir et sur « Tout marquer comme lu » → `markNotificationsSeen(isoOuverture)`.

### 5.5 Performances

- `groupNotices` mémoïsé sur `(notices, seenAt)` ; `classify` mémoïsé par `last_error` (`Map`,
  ≤ 5 000 entrées) : 2 000 échecs = quelques dizaines de messages distincts.
- Rendu : en-têtes seuls quand replié ; dépliés par tranches de 50 (« Afficher 50 de plus ») ;
  aucun `<pre>` monté tant que « Détail technique » est fermé.
- Pas de sondage de la liste : événements + réconciliation par compteur.
- Effacement de masse : un seul `ackJobs` (paquets côté Rust), un seul `setState`.

### 5.6 Tests

Vitest (`npm test`) :
- `signature.test.ts` : chaque règle sur un message réel (messages de `ipc/demo/text.ts` et de
  `vk-agents/src/tools.rs`) ; `ocr_pdf` gagne sur `file_missing` ; `normalize` retire chemins,
  fichiers, nombres, URLs, guillemets ; deux messages ne différant que par le chemin → même clé ;
  repli : titre sans chemin, ≤ 80 car., coupé au mot.
- `group.test.ts` : 204 OCR + 4 xref → 2 groupes, ordre, `unseen` selon `seenAt`, `family` = « PDF »,
  `summarize` = `OCR impossible ×204 · PDF illisible ×4`.
- `burst.test.ts` : 12 échecs même clé en < 2 s → 1 toast « 12 échecs » ; clé différente → 2ᵉ toast ;
  > 3 → toast de débordement ; hors fenêtre → nouveau toast.
- `NotificationsProvider.test.tsx` (mock) : effacer → disparaît, `ackJobs` appelé ; Annuler → revient ;
  rejet IPC → rollback ; `job_updated` déjà `failed` → pas de toast ; ré-échec après relance → renotifié.
- `NotificationCenter.test.tsx` : Échap ferme et rend le focus ; ↑/↓ entre groupes ; Entrée déplie ;
  pagination 50.

Rust (`cargo test -p vk-queue -p vk-engine`) :
- migration : base v1 (sans colonne) → ouverte deux fois → colonne présente une fois, `meta.schema = 2` ;
- `ack` true/false, ignoré si `state != failed`, > 500 ids ;
- `update` vers `queued` remet `acked_at` à NULL ; `update` en restant `failed` le conserve ;
- `Engine::retry` puis nouvel échec → `failed_open` ré-incrémenté ;
- `failure_counts` avec et sans `notif_seen_at` ; `list_open_failures` exclut les acquittés.

## 6. Hors périmètre / suites

- Cause racine des échecs PDF (autre session) et éventuelle commande `retry_jobs` en masse.
- **Code d'erreur structuré** (`Job.error_code` issu de la variante `VkError` + règle) pour ne plus
  dépendre de regex sur des messages ; porter alors `RULES` en Rust (partagé CLI / notification système / tray).
- Révéler le fichier source dans le Finder (nécessite le plugin d'ouverture et une règle de jail).
- `needs_review` / `waiting_budget` dans le centre (aujourd'hui couverts par « À réviser » et le budget).
- Historique filtré « échecs » avec lien profond depuis une notification (`go("history", {job})`).
- Purge automatique des acquittements anciens (aucun besoin : la colonne ne coûte rien).
