# Audit du workflow d'ingestion — novembre 2026

Relecture seule du code (aucune modification) + interrogation **en lecture seule** de la base
réelle de l'app (`~/Library/Application Support/org.vault-keeper.Vault-Keeper/vk.sqlite`,
`sqlite3 -readonly "file:…?mode=ro"`, agrégats uniquement), le 27/11/2026 vers 13 h 45.

**Références de code** : commit `2a711b1` (`main`), identique à `99d347b` pour tous les fichiers
cités sauf mention contraire. L'app en cours d'exécution est le build debug de la branche
`9Chrk/ui-redesign-ascii-art-72ae72` (PID observé `vault-keeper-app`) : même logique moteur pour
les chemins audités (cette branche ajoute surtout le multi-coffres ; dans son `vk-engine/src/lib.rs`
les numéros de ligne sont décalés d'environ +25 après la ligne 263). Les fichiers UI cités avec le
préfixe `[ui-redesign]` viennent de cette branche (c'est l'écran que voit l'utilisateur) ; sans
préfixe, il s'agit de `app/ui/src` de ce worktree.

Hors périmètre (session parallèle) : rasterisation des PDF scannés (`hayro`) et relance en masse.
Ce qui les **entoure** est signalé (§ 5, § 9, problèmes 5, 6, 7, 16).

---

## Résumé

- **La conversion ne continue pas pendant la pause.** 145 jobs sont bloqués à l'étape `detect`
  depuis le 26/11 à 23 h 54 (aucun artefact `kind`) alors que l'app tourne : le worker « étapes
  gratuites » ne regarde que les 200 jobs `queued` les plus récemment modifiés, et ce sont tous
  des jobs déjà convertis (`classify`) remis en file par `requeue_paused_jobs` malgré la pause
  globale toujours active. En plus, après un clic « Pause » dans la session, l'OCR reçoit un jeton
  déjà annulé : tout PDF scanné / image passe `Paused` à `convert`.
- **Les échecs se multiplient à chaque redémarrage du daemon.** La déduplication ignore les jobs
  `failed` et le scan initial est relancé à chaque sauvegarde de profil / démarrage : les 104
  fichiers en échec ont été recréés 3 fois (23 h 54, 00 h 32, 10 h 57), soit 312 jobs `failed`,
  chacun réessayé 3 fois (erreurs déterministes classées `Other`).
- **Les compteurs de l'Accueil sont faux.** « En cours 91 » et « 208 en échec » sont calculés sur
  les 300 derniers jobs chargés par l'UI (vérifié : 91 `queued` + 208 `failed` + 1 `paused` = 300).
  Il n'y a **aucun** job `running` ; les vrais totaux sont 915 `queued` et 316 `failed`.
- **« ≈ 15,1 M tok » est surestimé d'environ 2,5×.** 11,4 M viennent de 145 jobs pas encore
  convertis, estimés sur les octets bruts (un PDF ≥ 400 Ko compte ≈ 86–97 k tokens, quelle que soit
  sa taille). Estimation réaliste pour les 916 jobs : **≈ 6 M** (§ 10).
- **« Reprendre » ne fait rien de visible ici** : la source `inbox` (le seul watcher, origine des
  915 jobs) est aussi en pause (`source:inbox = 1`). Après reprise globale, chaque job retombe
  `Paused` à `classify` ; l'Accueil n'affiche que la pause globale et passe à « Au repos ».
- **Les jobs `Skipped` ne peuvent jamais être relancés** (`retry` les refuse, la déduplication les
  renvoie tels quels, l'historique les masque), alors que « OCR absent » produit justement des
  `Skipped` et que le nouveau message conseille `vk retry --failed`.
- **La base fait 3,7 Go** : l'artefact `raw` (fichier source complet) est gardé dans SQLite pour
  chaque job, pour toujours (3,5 Go, dont 1,9 Go pour des jobs en échec).
- **Le worker peut mourir ou se dédoubler en silence** : erreur de démarrage avalée (`.ok()`),
  erreurs du worker non journalisées, pas de `catch_unwind`, ancien worker non arrêté au
  redémarrage du daemon, prise de job non atomique.
- **Configuration LLM fragile** : le routage pointe vers le fournisseur `ollama` désactivé dont le
  modèle `qwen2.5:7b` n'est pas installé (4 jobs `failed` en `HTTP 404`, réessayés) ; le repli se
  fait silencieusement vers `ollama-2` (`deepseek-r1:7b`).

### État réel de la base (lecture seule)

| état | étape | jobs | Σ est_tokens |
|---|---|---|---|
| queued | classify | 770 | 3 691 759 |
| queued | detect | 145 | 11 438 469 |
| paused | classify | 1 | 3 445 |
| failed | convert | 312 | 28 472 868 (non compté) |
| failed | distill | 4 | 11 052 |
| cancelled / applied / skipped | — | 6 / 2 / 1 | — |

Pauses : `global = 1` (depuis le 26/11 16 h 56), `source:inbox = 1` (depuis le 27/11 00 h 11),
`provider:ollama = 0`. Dernière écriture dans `jobs` : 27/11 11 h 02 (worker vivant mais inactif).

Erreurs (`failed` / `convert`) : 182 × `tesseract : Error opening data file …/tessdata/fra.traineddata`,
91 × `Pdf reading is not supported / Leptonica`, 39 × `PDF illisible (xref)` / `PDF malformé`
(13 fichiers × 3 jobs). `failed` / `distill` : 3 × `HTTP 404 : model 'qwen2.5:7b' not found`,
1 × `transport : http://127.0.0.1:11434/api/chat …`.

---

## Schéma du flux

```
 UI (drop / Déposer)                     Dossier suivi (vk-watch)
 Dashboard.tsx:26 submitPaths            notify-debouncer-mini 1,5 s + initial_scan(5000)
        │ invoke("submit_paths")                   │ WatchEvent (canal non borné)
        ▼                                          ▼
 src-tauri lib.rs:55  ──────────►  Engine::submit_file  lib.rs:270  (lit TOUT le fichier)
                                   Engine::submit_bytes lib.rs:283
                                     sha256, est_tokens = octets bruts / 4   (lib.rs:304)
                                     Queue::enqueue → find_by_sha (dédup, ignore failed/cancelled)
                                     artefact "raw" = fichier complet dans SQLite
                                           │ job queued / detect
                                           ▼
 worker unique (vk_watch_handle.rs:43) : run_until_idle(50) → run_once
   ├─ pause globale ? → run_free_stages_once : 200 queued les + récents, stage < Classify
   └─ sinon → next_runnable : queued, priorité DESC, created_at ASC
                                           ▼
 Engine::process → process_inner (pipeline.rs:96) : state = Running, boucle d'étapes
   Detect ─► Convert ─► Archive ─► Redact ─► Classify ─► Route ─► Distill ─► Plan ─► Review ─► Apply ─► Garden
   (vk-ingest) (NeedsTool→  (vk-vault   (Redactor)  (pause?   (pause?   (LLM,     (vk-plan) (auto ou  (vk-vault  (autolink)
               vk-agents    archive_raw)             LLM)      règles)   budget)             NeedsReview) WritePlan)
               tesseract)
   erreurs : Cancelled/Paused → Paused ; Budget → WaitingBudget ; sécurité → Failed ;
             autres → attempts+1, Queued si < 3 (réessai immédiat), sinon Failed
                                           ▼
 Événements EventHub → bridge_events (src-tauri lib.rs:317) → UI store (toast, refresh 5 s)
 Historique : history.rs (Applied/Failed/Cancelled + journal d'annulation) ; Revue : approve/reject
```

---

## 1. Dépôt (drag & drop, `submit_*`)

**Ce qui se passe.** `[ui-redesign]` / `Dashboard.tsx:26` appelle `submitPaths` →
`app/src-tauri/src/lib.rs:55-68` (`submit_paths`, commande **synchrone**, jusqu'à 1000 chemins) →
`Engine::submit_file` (`crates/vk-engine/src/lib.rs:270-281`) qui lit le fichier entier
(`MAX_INPUT` = 64 Mo) puis `submit_bytes` (`lib.rs:283-311`) : coffre (watcher, sinon défaut),
pipeline, sha256, estimation, `Queue::enqueue`, artefact `raw`.

**Problèmes vérifiés.**
- Un dossier déposé est ignoré **sans aucun message** (`app/src-tauri/src/lib.rs:59-61`, `continue`).
- Un fichier déjà connu (même sha, job non `failed`/`cancelled`) est renvoyé et compté comme
  « ajouté à la file » (`Dashboard.tsx:26`, `lib.rs:62-63` pousse `j` même si `created == false`),
  y compris s'il est `applied` ou `skipped` : l'utilisateur croit qu'il va être traité.
- `submit_paths` est une commande Tauri non `async` : lecture + sha256 de centaines de Mo sur le
  fil principal (gel de l'UI pendant un gros dépôt).
- Estimation de tokens faite sur les octets bruts (§ 10).
- L'artefact `raw` complet est stocké dans SQLite (`lib.rs:307`) et jamais supprimé (§ 8).

## 2. Watcher (`vk-watch`, scan initial, debounce, déduplication)

**Ce qui se passe.** `vk_watch_handle::spawn` (`crates/vk-engine/src/vk_watch_handle.rs:21-60`) :
démarre `notify` (debounce 1,5 s, `crates/vk-watch/src/lib.rs:112-136`), envoie le **scan initial**
(`initial_scan(w, 5000)`, `vk_watch_handle.rs:27-30`) dans le même canal, un fil « watcher » appelle
`submit_file` pour chaque événement (`:33-41`), un fil « worker » traite la file (`:43-58`).
Le daemon est relancé à **chaque** sauvegarde de profil / fin d'onboarding (`restart_daemon`,
`app/src-tauri/src/lib.rs:35-40`, appelé l. 206, 217, 287).

**Problèmes vérifiés.**
- **Réinjection des échecs à chaque redémarrage** : `find_by_sha` exclut `failed`
  (`crates/vk-queue/src/lib.rs:214`), donc chaque scan initial recrée un job neuf pour chaque
  fichier en échec. Base : 104 chemins ont 3 jobs `failed` chacun, créés en grappes à 23 h 54,
  00 h 32 et 10 h 57 (3 × 104 = 312). Chaque recréation relance 3 tentatives d'OCR.
- **Coût du scan initial** : chaque redémarrage relit intégralement les 1026 fichiers suivis
  (≈ 3,5 Go) pour recalculer le sha avant de découvrir qu'ils sont déjà en base
  (`vk_watch_handle.rs:27-30` + `lib.rs:278`). Aucun cache `(chemin, taille, mtime)`.
- Erreurs du debouncer avalées : `if let Ok(events) = res` (`crates/vk-watch/src/lib.rs:124`) —
  un débordement FSEvents / une erreur de surveillance perd des fichiers sans trace.
- La doc annonce l'exclusion des fichiers « en cours d'écriture (taille instable) »
  (`crates/vk-watch/src/lib.rs:5`) mais seul le debounce existe : une copie lente (iCloud, réseau)
  qui marque une pause > 1,5 s produit un job sur un fichier tronqué (sha différent, donc un 2ᵉ job
  quand la copie se termine).
- « Pause » d'un dossier suivi (écran Dossiers suivis) pose `PauseScope::Source` : le watcher
  continue d'ingérer, seules les étapes LLM sont bloquées ; rien ne le dit à l'Accueil (§ 11).

## 3. File d'attente (`vk-queue`, états, priorités, reprise)

**Ce qui se passe.** Table `jobs` (`crates/vk-queue/src/lib.rs:28-44`), `next_runnable`
(`:237-247`, `queued` par priorité puis ancienneté, 50 premiers), `recover()` (`:325-327`, `running`
→ `queued`, appelé seulement à `Engine::open`, `crates/vk-engine/src/lib.rs:151`),
`pending_estimate` (`:337-346`, `queued + paused + waiting_budget`).

**Problèmes vérifiés.**
- **Famine des étapes gratuites en pause** : `run_free_stages_once` (`crates/vk-engine/src/lib.rs:343-351`)
  ne parcourt que `list(Some(Queued), 200)`, trié par `updated_at DESC` (`queue/src/lib.rs:228`).
  Base : les 200 premiers sont 200 jobs à `classify` (remis en file le 27/11 à 00 h 14 : 00) ; les
  145 jobs à `detect` (modifiés 23 h 54) ne sont jamais vus. Résultat : `Ok(None)` en boucle, la
  conversion est arrêtée depuis ~14 h. **Bloquant.**
- `requeue_paused_jobs` (`lib.rs:402-410`) remet en file **tous** les `Paused` et `WaitingBudget`
  dès qu'une pause quelconque est levée (`set_pause(_, false)`, `lib.rs:394-396`) ou que le LLM
  local sort de la pause thermique (`thermal.rs:164-167`), même si la pause globale ou celle de la
  source est toujours active. C'est ce qui a rempli la fenêtre ci-dessus.
- Prise de job non atomique : `next_runnable` (SELECT) puis `update_unless_cancelled(Running)` dans
  `process_inner` (`pipeline.rs:96-99`). Deux workers (voir § 7) peuvent prendre le même job ; la
  table `active` (`lib.rs` `process`, `pipeline.rs:86-94`) est alors écrasée.
- `recover()` n'existe qu'à l'ouverture : un worker mort laisse ses jobs `running` jusqu'au
  prochain lancement de l'app.
- `pending_estimate` compte aussi les jobs déjà passés par le LLM (ex. `queued` à `apply` après une
  approbation) : leur `est_tokens` n'est jamais remis à 0.

## 4. Conversion (`vk-ingest`, `NeedsTool`)

**Ce qui se passe.** `Stage::Detect` (`pipeline.rs:234-251`) pose `kind` et applique les règles
`skip` sur le nom ; `Stage::Convert` (`pipeline.rs:252-299`) appelle `Registry::convert`
(`crates/vk-ingest/src/lib.rs:142-167`), `NeedsTool` → `vk_agents::tools::run`, puis recalcule
`est_tokens` et stocke `doc`.

**Problèmes vérifiés.**
- **Erreurs déterministes réessayées** : « PDF illisible (xref) », « PDF malformé », sortie
  tesseract non nulle sont des `VkError::Other` → `attempts += 1`, `Queued` si < 3
  (`pipeline.rs:141-144`), réessai **immédiat** (pas de délai). Base : les 13 PDF à xref cassée ont
  chacun 3 jobs × 3 tentatives.
- `let _ = self.submit_bytes(…)` (`pipeline.rs:292`) : une conversation d'un export ChatGPT/Claude
  qui échoue à la soumission est perdue sans log.
- Regex de règle `skip` invalide silencieusement ignorée (`pipeline.rs:243-247`, `unwrap_or(false)`).
- `Detect` stocke `kind` mais `Registry::convert` re-détecte (`vk-ingest/src/lib.rs:146`) : sans
  conséquence aujourd'hui, mais deux sources de vérité.
- Dans `main`, le texte issu d'un outil (`NeedsTool`) n'est ni tronqué à `MAX_TEXT` ni nettoyé des
  `\0` (seul `Converted::Docs` l'est, `vk-ingest/src/lib.rs:157-165`) — **à vérifier** dans le
  nouveau `crates/vk-engine/src/ocr.rs` de la session parallèle.

## 5. OCR / outils (`vk-agents::tools`)

**Ce qui se passe (main).** `tools::run("ocr")` (`crates/vk-agents/src/tools.rs:18-36` au commit
`2a711b1`) lance `tesseract <chemin> stdout -l fra+eng` dans le bac à sable, timeout 300 s, avec le
jeton `cancel_token_for_job(&id, "local-tools")` (`pipeline.rs:272`).

Corrigé par la session parallèle (non audité en détail) : PDF brut passé à tesseract, lecture du
chemin source au lieu de l'artefact `raw`, repli `eng` si `fra` absent.

**Problèmes qui entourent ce correctif.**
- **L'OCR est annulé par la pause globale** : `set_pause(Global, true)` annule le jeton global et ne
  le remplace qu'à la reprise (`crates/vk-engine/src/lib.rs:382-383`) ; `cancel_token_for_job`
  l'inclut (`lib.rs:422-427`) ; `run_sandboxed` vérifie l'annulation toutes les 30 ms et tue le
  process (`crates/vk-agents/src/lib.rs:151-160`) ; `process_inner` transforme `Cancelled` en
  `Paused` (`pipeline.rs:128`). Donc après un clic « Pause » dans la session, **chaque** PDF scanné
  / image / audio finit `Paused` à `convert` et n'est plus repris par le worker gratuit (il ne lit
  que les `queued`). Après un redémarrage de l'app avec la pause persistée, le jeton global est neuf
  (`lib.rs:169`) et l'OCR tourne : comportement incohérent selon la session. Le nouveau
  `ocr.rs:79` garde ce jeton.
- `fra.traineddata` absent : 182 échecs dans la base. Le repli `eng` de la session parallèle règle
  l'échec, mais la cause doit apparaître dans `vk doctor` **et** dans l'UI (aujourd'hui le message
  brut de tesseract est affiché en toast, `store.tsx:62`).
- OCR long (67 pages, jusqu'à 300 s par appel) sur le **worker unique** : il bloque toute la file
  (LLM compris). À prévoir : une file « outils » séparée ou un budget de temps par job.
- Le message `OCR_MISSING` du correctif conseille `vk retry --failed`, mais un job « OCR absent »
  est `Skipped` et `retry` refuse `Skipped` (`lib.rs:633`) ; la commande `retry --failed` n'existe
  pas encore dans `crates/vk-cli/src/main.rs:90`. La relance en masse doit inclure `Skipped`
  (motif outil absent), remettre `attempts` à 0 et dédoublonner les 104 × 3 jobs par sha.

## 6. Classify / LLM / Distill

**Ce qui se passe.** `classify_stage` (`crates/vk-engine/src/classify.rs:28-62`) : contrôle pause
globale (`:33`), thermique (`:36`), source (`:37`), heuristique puis classeur LLM optionnel (erreurs
non-pause → heuristique gardée). `Stage::Route` (`pipeline.rs:332-405`) recontrôle les pauses,
choisit le fournisseur et l'action. `stage_distill` (`crates/vk-engine/src/actions.rs`) construit la
requête, estime (`:318-326`, `Event::CostEstimated`), vérifie le budget, appelle le LLM.

**Problèmes vérifiés.**
- Erreurs HTTP du fournisseur toutes en `VkError::Other` (`crates/vk-llm/src/providers.rs:57-64`) :
  un `404 model not found` (configuration) est réessayé 3 fois puis `Failed` avec le message brut.
  Base : 3 jobs `HTTP 404 : model 'qwen2.5:7b' not found`, `attempts = 4`.
- Profil réel : `llm.routing.classify/distill = "ollama"`, fournisseur `enabled = false`, modèle
  `qwen2.5:7b` absent d'Ollama (installés : `qwen2.5-coder:7b`, `deepseek-r1:7b`,
  `qwen2.5vl:7b`). Avec `local_fallback = true`, `vk_llm::select` bascule sans le dire vers
  `ollama-2` (`crates/vk-llm/src/lib.rs:60-87`). Aucune vérification « modèle installé » avant de
  lever la pause.
- `thermal_gate` (`thermal.rs:118-123`) bloque **toutes** les étapes LLM, y compris vers un
  fournisseur API, quand le LLM local est bridé : choix assumé (pas de bascule silencieuse) mais
  non expliqué à l'utilisateur.
- `classify.rs:41` et `pipeline.rs:344` lisent `redacted` avec `unwrap_or_default()` : un artefact
  manquant donne un texte vide au lieu d'une erreur.

## 7. Worker, pause et reprise (orchestration)

**Problèmes vérifiés.**
- Au démarrage, `engine.spawn_daemon().ok()` (`app/src-tauri/src/lib.rs:371`) : si un watcher ne
  démarre pas, **il n'y a pas de worker du tout** (watchers et worker sont créés ensemble) et rien
  ne le signale. `restart_daemon` (`lib.rs:35-40`) remet d'abord le daemon à `None` : en cas
  d'erreur, plus de worker jusqu'au redémarrage de l'app.
- Erreurs du worker non journalisées : `Ok(0) | Err(_) => sleep(700 ms)`
  (`vk_watch_handle.rs:53-54`). Une erreur SQLite répétée = file figée sans message.
- Pas de `catch_unwind` autour de `process` : une panique d'une dépendance (zip, quick-xml,
  plugin…) tue le fil worker ; le job reste `running` jusqu'au prochain `Engine::open`.
- Redémarrage du daemon sans attendre l'ancien worker : `Drop` pose seulement `stop`
  (`vk_watch_handle.rs:15-19`), vérifié **entre** deux lots de 50 jobs (`:44`, `:52-53`) ; pendant
  ce lot, deux workers tournent (voir prise non atomique, § 3).
- `advance` avale une erreur d'écriture : `Err(_) => true` (`pipeline.rs:163`) — le job continue
  avec un état non persisté (une reprise refera l'étape).
- En régime thermique `Paused`, `max_concurrent_jobs == 0` arrête **toutes** les étapes, y compris
  la conversion (`vk_watch_handle.rs:48-51`) ; `max_concurrent_jobs > 1` n'a aucun effet (un seul
  worker).
- Raccourci global et tray : `let _ = engine.set_pause(…)` (`app/src-tauri/src/lib.rs:313`,
  `app/src-tauri/src/tray.rs:144`).

## 8. Plan (`vk-plan`) et écriture (`vk-vault`)

**Ce qui se passe.** `Stage::Archive` (`pipeline.rs:301-309`) écrit l'original dans
`99-Archives/AAAA/MM/` **avant** toute revue ; `Stage::Plan` construit le `WritePlan` ; `Stage::Apply`
(`pipeline.rs:488-514`) : snapshot git optionnel, `vault.apply`, journal d'annulation, index de
recherche.

**Problèmes vérifiés.**
- Archive sans `raw` : `unwrap_or_default()` (`pipeline.rs:303`) archive un fichier **vide** au lieu
  d'échouer.
- Fenêtre de double écriture : `vault.apply` (`:497`) puis `record_undo` (`:511`), `put_json`,
  `index_written` (`:513`, indexation synchrone) avant `advance`. Un arrêt dans cette fenêtre ⇒
  `recover()` relance `Apply` ⇒ section datée en double et écriture non annulable.
- Rollback silencieux : `let _ = self.revert_unlocked(u, true)` (`crates/vk-vault/src/lib.rs:441-445`)
  et suppression de la source d'un déplacement ignorée (`:434`) ; `sync_all().ok()` (`:244`).
- Texte de la zone de dépôt « rien n'est écrit sans plan révisable » (`Dashboard.tsx:67` de ce
  worktree) : faux pour l'archive brute, écrite dans le coffre dès l'étape `Archive` (base : 777
  archives, ≈ 1,1 Go de PDF copiés dans le coffre `etude` pendant la pause).
- **Stockage** : l'artefact `raw` n'est jamais supprimé après `Archive` / `Apply` : 1235 lignes,
  3 541 Mo dans `vk.sqlite` (3,7 Go au total), dont 1 867 Mo pour les 312 jobs `failed`.

## 9. Historique et revue

**Ce qui se passe.** `history()` (`crates/vk-engine/src/history.rs:68-90`) liste
`Applied/Failed/Cancelled` (`:9`) avec les fichiers du journal ; `approve` (`lib.rs:592-613`),
`reject`, `send_to_inbox`, `retry` (`lib.rs:631-644`).

**Problèmes vérifiés.**
- `Skipped` absent de l'historique (`history.rs:9`) et refusé par `retry` (`lib.rs:633`) ; la
  déduplication (`queue/src/lib.rs:214`) renvoie le job `skipped` existant si on redépose le
  fichier : **aucun chemin** pour relancer un job « OCR absent » / « document vide » après
  installation de l'outil.
- `retry` ne remet pas `attempts` à 0 (`lib.rs:639-641`) : un job relancé après 3 échecs repasse
  `Failed` à la première erreur.
- L'historique est noyé par les doublons (312 `failed` pour 104 fichiers).
- `approve` est synchrone sur le fil principal (commande non `async`, `app/src-tauri/src/lib.rs:91`)
  et exécute `Apply` + `Garden` + snapshot git (sous-process) ; il passe le job `Queued` avant
  `process` (`lib.rs:607-612`), ce qui laisse le worker le prendre en parallèle.
- `ArchiveOnly` termine `Applied` **avec** `last_error = "archivé sans note (règle)"`
  (`pipeline.rs:402`) : un succès porte un champ « erreur ».

## 10. Examen dédié 1 — « ≈ 15,1 M tok en attente »

**Chemin.** `[ui-redesign] Dashboard.tsx:70-72` (et l'en-tête `App.tsx:93-95` de ce worktree)
affiche `status.pending_tokens` → `ipc/api.ts` `status: () => invoke("status")` →
`app/src-tauri/src/lib.rs:45-47` → `Engine::status` (`crates/vk-engine/src/lib.rs:532-534`) →
`Queue::pending_estimate` (`crates/vk-queue/src/lib.rs:337-346`) :
`SUM(est_tokens) WHERE state IN ('queued','paused','waiting_budget')`.
Vérifié en base : 3 691 759 + 11 438 469 + 3 445 = **15 133 673**.

**Avant `Convert`** (`lib.rs:304`) :
`estimate_tokens(from_utf8_lossy(&bytes[..min(len, 400_000)])).min(200_000)` avec
`estimate_tokens = ceil(chars / 4)` (`crates/vk-types/src/lib.rs:453-456`).
- Sur un binaire, `from_utf8_lossy` produit ≈ 1 caractère par octet (base : max 96 962 tokens ≈
  387 800 caractères pour 400 000 octets). Tout fichier ≥ 400 Ko vaut donc **≈ 86–97 k tokens**,
  quelle que soit sa taille ; le plafond `min(200_000)` est inatteignable (max théorique 100 000).
- Un PDF scanné de 15 Mo ne compte donc **pas** 4 M tokens (ce serait ≈ 3,9 M sans la fenêtre de
  400 Ko) mais ≈ **97 k**. Base : 133 PDF à `detect`, moyenne 85 971, total 11,4 M — 76 % du total
  affiché pour 16 % des jobs.
- L'estimation ignore le pipeline : `cours-sync` / `archive-only` (aucun appel LLM) reçoivent la
  même estimation ; `llm.policy = off` aussi.

**Après `Convert`** (`pipeline.rs:296-297`) :
`estimate_tokens(texte[..max_input_chars]) + max_output_tokens / 2` → pour `ingest-default`
(24 000 caractères, 4 000 tokens de sortie) : **au plus 8 000**. Manquent : le prompt système
(`distill.md` + dossiers + catalogue), l'appel `classify` (`classifier.max_input_chars` = 4 000 +
`classify.md` + 200 en sortie), un éventuel relecteur (mode vote). Base : 770 jobs convertis,
moyenne 4 874.

**Exemple chiffré — PDF scanné de 15 Mo, 67 pages, `ingest-default`, Ollama local.**

| | calcul | tokens |
|---|---|---|
| Affiché avant `Convert` | 400 000 octets → ≈ 388 000 caractères / 4 | **≈ 97 000** |
| Affiché après `Convert` (OCR réussi, ≈ 1 800 car./page ⇒ 120 000 car.) | min(120 000, 24 000)/4 + 4 000/2 | **8 000** |
| Réel attendu | classify : 4 000/4 + ≈ 200 (prompt) + ≤ 200 ≈ 1 400 ; distill : 24 000/4 + ≈ 600 (prompt + dossiers, plus le catalogue) + sortie réelle ≈ 1 500 ≈ 8 100 | **≈ 9 500** |

**Estimation proposée** (fonction pure dans `vk-engine`, appelée à la soumission puis après
`Convert`) :

```
si le pipeline n'a ni classify ni distill, ou llm.policy = off  → 0
chars = texte converti si disponible, sinon
        texte brut (UTF-8 valide), sinon
        PDF : pages × 1 800 (pages comptées sans rendu : /Type /Page, ou hayro), sinon
        max_input_chars (borne prudente)
doc_in   = min(chars, pipe.max_input_chars) / 4
classify = si classify ∈ stages : min(chars, classifier.max_input_chars)/4 + tok(classify.md) + 200
distill  = doc_in + tok(prompt rendu, mesuré une fois par coffre) + sortie attendue
sortie attendue = min(pipe.max_output_tokens, 300 + doc_in / 4)
est = classify + distill   (× 2 si mode vote)
```

Mettre `est_tokens = 0` quand le job a passé `Distill` (ou est `Skipped`/`Failed`/`Applied`) et
afficher « ≈ X tok (estimation) » à côté du nombre de jobs **non convertis** (« dont N non encore
convertis »).

**Ordre de grandeur réaliste pour les 916 jobs** : 770 convertis × (4 874 + ≈ 1 500 de prompts et
classify) ≈ 4,9 M ; 133 PDF non convertis × ≈ 9 500 ≈ 1,3 M ; 12 textes ≈ 0,02 M ⇒ **≈ 6 M**
(fourchette 5–7 M selon la sortie réelle), au lieu de 15,1 M. En `local_only`, ce sont des tokens
locaux (coût 0 €) : l'indicateur utile est plutôt une **durée** estimée (tokens / débit mesuré
d'Ollama, déjà disponible via `usage.latency_ms`).

## 11. Examen dédié 2 — « En pause — l'IA attend, la conversion continue » et « Reprendre »

**Chemin du clic.** `[ui-redesign] App.tsx:175` (`b?.setPause({ scope: "global" }, !globalPaused)`,
même chose `App.tsx:100` dans ce worktree) → `ipc/api.ts` `setPause` (`[ui-redesign] :286`,
`:194` ici) → `invoke("set_pause")` → `app/src-tauri/src/lib.rs:162-164` → `Engine::set_pause`
(`crates/vk-engine/src/lib.rs:379-399`) : écrit `pauses`, remplace le jeton global
(`:383`), `requeue_paused_jobs` (`:403-411` : tous les `Paused` et `WaitingBudget` → `Queued`, un
événement par job), `Event::PauseChanged` → `store.tsx` appelle `refresh()`.
Reprise côté worker : `vk_watch_handle.rs:53` → `run_until_idle` → `run_once` (`lib.rs:332-340`) →
`next_runnable` → `process`.

**La reprise remet-elle bien en file ?** Oui pour `Paused`/`WaitingBudget` ; non pour `Skipped` et
`Failed` (attendu). Le worker les reprend par ordre de création.

**Le libellé est-il vrai ?** Non, dans trois cas vérifiés :
1. **Famine** : avec ≥ 200 jobs `queued` déjà convertis plus récents, les jobs à `detect` ne sont
   jamais convertis (§ 3) — cas actuel : 145 jobs immobiles depuis 23 h 54.
2. **OCR annulé** par le jeton global dès qu'on a cliqué « Pause » dans la session (§ 5) : PDF
   scannés / images / audio passent `Paused` à `convert`.
3. **Pause thermique** : le worker ne traite plus rien du tout (`vk_watch_handle.rs:48-51`).

**Les 91 « En cours » sont-ils en cours ?** Non. `[ui-redesign] Dashboard.tsx:32` compte
`running || queued` dans `jobs`, qui ne contient que les 300 jobs les plus récemment modifiés
(`[ui-redesign] store.tsx:46`, `listJobs(undefined, 300)`). Vérifié en base : la fenêtre des 300
contient 91 `queued`, 208 `failed`, 1 `paused` ; **0 `running`**. Les vrais totaux (déjà fournis par
`Status.counts`, `lib.rs:559`) sont 915 `queued` et 316 `failed`. Ces 91 jobs sont figés (pause
globale + famine), pas en cours.

**Cas où « Reprendre » ne fait rien de visible.**
- **Cas actuel** : `source:inbox = 1`. Les 915 jobs viennent du watcher `inbox`. Après reprise
  globale, chaque job à `classify` est repris puis rejeté par `source_paused`
  (`classify.rs:37-39`, `pipeline.rs:340-342`) → `Paused` « source en pause ». Il sort du compteur
  « En cours » (qui ne compte pas `paused`), le bandeau passe à « Au repos », mais 916 jobs restent
  « en attente ». Seuls les 145 jobs à `detect` avancent (conversion), puis s'arrêtent aussi.
  L'Accueil n'affiche que la pause globale (`[ui-redesign] Dashboard.tsx:46`).
- Daemon absent (échec de `spawn_daemon` avalé, § 7) : rien ne bouge.
- Régime thermique `Paused` : rien ne bouge, et `thermal_gate` rejette les étapes LLM.
- Fournisseur indisponible : en reprenant, les 770 jobs partent au LLM ; avec le routage actuel
  (fournisseur désactivé, modèle absent) ou Ollama arrêté, ils risquent de finir `Failed` après
  3 tentatives chacun (erreur `Other`), en quelques minutes.
- Erreur de `set_pause` : la promesse n'est pas interceptée (`App.tsx:100`, `[ui-redesign] :175`),
  aucun message.
- `set_pause` est une commande synchrone : `requeue_paused_jobs` fait `get` + `UPDATE` + événement
  pour chaque job (jusqu'à 10 000) sur le fil principal → gel de l'UI au clic.

---

## Tableau des problèmes

| # | Problème | Gravité | Fichier:ligne | Correctif proposé | Statut |
|---|---|---|---|---|---|
| 1 | Famine des étapes gratuites en pause : seuls les 200 `queued` les plus récents sont examinés ; 145 jobs à `detect` bloqués depuis 23 h 54 | bloquant | `crates/vk-engine/src/lib.rs:343-351`, `crates/vk-queue/src/lib.rs:228` | Requête dédiée `next_free_runnable` : `WHERE state='queued' AND stage IN ('detect','convert','archive','redact') ORDER BY priority DESC, created_at ASC LIMIT 1` ; test : 300 jobs `classify` récents + 1 job `detect` ancien en pause ⇒ le job `detect` est converti | corrigé (ce lot) |
| 2 | `requeue_paused_jobs` remet en file tous les `Paused` même si la cause (pause globale, source, thermique) est toujours active | majeur | `crates/vk-engine/src/lib.rs:402-410`, `:395-397`, `crates/vk-engine/src/thermal.rs:164-167` | Ne requeue que les jobs dont la cause est levée (stocker la cause : `last_error` structuré ou colonne `paused_by`) ; au minimum, ne rien requeue si `global` est encore en pause | corrigé (ce lot) |
| 3 | L'OCR (outil local gratuit) utilise le jeton global : annulé dès qu'on clique « Pause » ⇒ `Paused` à `convert` ; comportement différent après redémarrage | majeur | `crates/vk-engine/src/lib.rs:382-383`, `:423-428`, `pipeline.rs:128`, `:272` (et nouveau `ocr.rs:79`) | Jeton « outils » indépendant de la pause globale (annulable seulement par `cancel`/`purge` du job) ; initialiser le jeton global annulé si la pause est persistée à l'ouverture | corrigé (ce lot) |
| 4 | Échecs réinjectés à chaque redémarrage du daemon (dédup ignore `failed`) : 104 fichiers × 3 jobs × 3 tentatives | bloquant | `crates/vk-queue/src/lib.rs:214`, `crates/vk-engine/src/vk_watch_handle.rs:27-30`, `app/src-tauri/src/lib.rs:35-40` | Dédup incluant `failed`/`skipped` pour les soumissions automatiques (watcher, scan) ; recréation seulement via `retry`/dépôt explicite | corrigé (ce lot) |
| 5 | Erreurs déterministes (PDF illisible, tesseract code ≠ 0, HTTP 4xx) en `VkError::Other` ⇒ 3 réessais immédiats | majeur | `crates/vk-engine/src/pipeline.rs:141-144`, `crates/vk-ingest/src/converters.rs:58-59` (main), `crates/vk-llm/src/providers.rs:57-64` | Variante `VkError::Permanent` (ou `Config`) pour fichier illisible, outil en échec, 400/401/403/404 ; réessai seulement pour transport/5xx/timeout, avec délai croissant | partiel (ce lot : étape Convert ; 4xx LLM restant) |
| 6 | Jobs `Skipped` impossibles à relancer : `retry` les refuse, dédup les renvoie, historique les masque ; message `OCR_MISSING` renvoie vers `vk retry --failed` (inexistant, et ne couvrirait pas `Skipped`) | majeur | `crates/vk-engine/src/lib.rs:633`, `crates/vk-queue/src/lib.rs:214`, `crates/vk-engine/src/history.rs:9`, `crates/vk-cli/src/main.rs:90` | `retry` accepte `Skipped` ; historique et relance en masse incluent `Skipped` (motif outil absent / document vide) | corrigé (ce lot) |
| 7 | `retry` ne remet pas `attempts` à 0 | mineur | `crates/vk-engine/src/lib.rs:639-641` | `j.attempts = 0` dans `retry` (et dans la relance en masse) | corrigé (ce lot) |
| 8 | Compteurs de l'Accueil calculés sur les 300 derniers jobs : « En cours 91 » (0 `running`, 915 `queued` réels), « 208 en échec » (316 réels) ; « En cours » compte `queued` | majeur | `[ui-redesign] app/ui/src/features/dashboard/Dashboard.tsx:32-35`, `[ui-redesign] app/ui/src/store.tsx:46` | Utiliser `status.counts` (déjà renvoyé par `Engine::status`, `lib.rs:559`) ; distinguer « en cours » (`running`) et « en file » (`queued`) | à corriger |
| 9 | `pending_tokens` surestimé (≈ 15,1 M au lieu de ≈ 6 M) : estimation sur octets bruts avant `Convert`, plafond `min(200_000)` mort, prompts et `classify` ignorés après | majeur | `crates/vk-engine/src/lib.rs:304`, `crates/vk-engine/src/pipeline.rs:296-297`, `crates/vk-types/src/lib.rs:453-456` | Estimateur du § 10 (0 sans étape LLM, PDF : pages × 1 800, bornes `max_input_chars`, prompts + classify, remise à 0 après `Distill`) | corrigé (ce lot) |
| 10 | « Reprendre » sans effet visible si la source est en pause (cas actuel `source:inbox`) ; l'Accueil n'affiche que la pause globale | majeur | `crates/vk-engine/src/classify.rs:37-39`, `pipeline.rs:340-342`, `[ui-redesign] Dashboard.tsx:46` | Afficher les pauses de source / fournisseur / thermique sur l'Accueil (« 915 jobs attendent : dossier "inbox" en pause ») avec bouton de reprise ciblé | à corriger |
| 11 | Libellé « la conversion continue » faux (famine, OCR annulé, pause thermique) | majeur | `[ui-redesign] Dashboard.tsx:46`, `app/ui/src/features/dashboard/Dashboard.tsx:68` | Corriger #1 et #3, puis afficher le nombre de jobs réellement en conversion ; en régime thermique `Paused`, dire « tout est suspendu » | à corriger |
| 12 | `spawn_daemon().ok()` au démarrage : pas de worker et aucun message si un watcher échoue ; worker couplé aux watchers | majeur | `app/src-tauri/src/lib.rs:371`, `:35-40`, `crates/vk-engine/src/vk_watch_handle.rs:21-26` | Séparer worker et watchers ; journaliser et afficher l'erreur ; un watcher en échec ne doit pas empêcher le worker | à corriger |
| 13 | Erreurs du worker avalées sans log ; pas de `catch_unwind` ⇒ worker mort en silence, jobs `running` jusqu'au redémarrage | majeur | `crates/vk-engine/src/vk_watch_handle.rs:53-54`, `crates/vk-engine/src/pipeline.rs:86-94` | `hub.log("error", …)` sur `Err` ; `catch_unwind` autour de `process` ⇒ job `Failed` « erreur interne » ; `recover()` périodique des `running` sans job actif | à corriger |
| 14 | Ancien worker non arrêté au redémarrage du daemon + prise de job non atomique ⇒ double traitement possible | mineur | `crates/vk-engine/src/vk_watch_handle.rs:15-19`, `:44-53`, `crates/vk-queue/src/lib.rs:237-247` | Claim atomique (`UPDATE … SET state='running' WHERE id=(SELECT …) RETURNING *`) ; `JoinHandle` + vérification de `stop` entre deux jobs | à corriger |
| 15 | Scan initial à chaque sauvegarde du profil : relit et hache tous les fichiers (≈ 3,5 Go ici) | majeur | `crates/vk-engine/src/vk_watch_handle.rs:27-30`, `crates/vk-engine/src/lib.rs:270-281`, `app/src-tauri/src/lib.rs:206`, `:217`, `:287` | Index `(watcher, chemin, taille, mtime) → sha` en base ; ne relancer le daemon que si les watchers ont changé | à corriger |
| 16 | `fra.traineddata` absent (182 échecs) : cause non remontée à l'UI, message brut de tesseract | mineur | `crates/vk-agents/src/tools.rs:32-34` (main) | Couvert en partie par la session parallèle (repli `eng`) ; ajouter l'état OCR (tesseract, `fra`) dans l'écran Réglages / Machine | à corriger |
| 17 | OCR long sur le worker unique : bloque toute la file | mineur | `crates/vk-engine/src/vk_watch_handle.rs:43-58` | File « outils » séparée (1 fil) ou budget de temps par job avec reprise page par page | à corriger |
| 18 | Raw complet gardé dans SQLite pour toujours : 3,5 Go d'artefacts `raw`, dont 1,9 Go pour des jobs `failed` | majeur | `crates/vk-engine/src/lib.rs:307`, `crates/vk-queue/src/lib.rs:349-352` | Supprimer `raw` après `Archive` (relire l'archive du coffre si besoin) et pour les jobs terminaux ; `VACUUM` incrémental | à corriger |
| 19 | Routage LLM vers un fournisseur désactivé dont le modèle n'est pas installé ; repli silencieux ; aucun contrôle avant reprise | majeur | profil (`llm.routing`), `crates/vk-llm/src/lib.rs:60-87` | Afficher le repli dans l'UI ; vérifier les modèles via `detect_llms` (Ollama `/api/tags`) avant de lever la pause ; 404 « modèle absent » en `Config` avec `ollama pull …` | à corriger |
| 20 | Messages techniques bruts affichés en toast (stderr tesseract, `transport : …`) | mineur | `app/ui/src/store.tsx:62` (`[ui-redesign] :68`), `crates/vk-engine/src/pipeline.rs:175-176` | Table de traduction erreur → message + action (installer, relancer, vérifier Ollama) ; détail technique dans un volet | à corriger |
| 21 | Dossier déposé ignoré sans message ; doublons comptés « ajoutés » ; `submit_paths` synchrone sur le fil principal | mineur | `app/src-tauri/src/lib.rs:55-68`, `app/ui/src/features/dashboard/Dashboard.tsx:26` | Renvoyer `{created, existing, ignored}` ; toast exact ; commande `async` + `spawn_blocking` | à corriger |
| 22 | `set_pause` et `approve` synchrones sur le fil principal (requeue O(N), Apply + git) ; erreurs de `setPause` non interceptées dans l'UI | mineur | `app/src-tauri/src/lib.rs:91-93`, `:161-164`, `app/ui/src/App.tsx:100` | Commandes `async` + `spawn_blocking` ; requeue en une requête SQL ; `.catch(toast)` | à corriger |
| 23 | `approve` passe le job `Queued` avant `process` : le worker peut le prendre en parallèle | mineur | `crates/vk-engine/src/lib.rs:607-612` | Passer directement `Running` (claim) avant `process` | à corriger |
| 24 | Debouncer : erreurs avalées ; pas de contrôle de taille stable malgré la doc | mineur | `crates/vk-watch/src/lib.rs:124`, `:5` | Journaliser les erreurs (et relancer un scan) ; vérifier taille/mtime stables sur 2 lectures avant d'émettre | à corriger |
| 25 | Sous-conversations d'un export perdues en silence | mineur | `crates/vk-engine/src/pipeline.rs:292` | Journaliser l'erreur, ou échouer le job parent | à corriger |
| 26 | `advance` avale l'erreur de persistance de l'étape | mineur | `crates/vk-engine/src/pipeline.rs:163` | Propager : `finish(Failed)` ou réessai | à corriger |
| 27 | Archive d'un fichier vide si `raw` manque ; textes vides si `redacted` manque | mineur | `crates/vk-engine/src/pipeline.rs:303`, `:338`, `classify.rs:41` | `ok_or_else(VkError::Other("artefact manquant"))` | à corriger |
| 28 | Double écriture possible après crash entre `vault.apply` et `advance` (journal, index synchrones) | mineur | `crates/vk-engine/src/pipeline.rs:497-514` | Marqueur `applied` posé avant l'index ; `Apply` idempotent (si `applied` existe, sauter) ; indexation hors étape | à corriger |
| 29 | Rollback et suppression de source de déplacement silencieux | mineur | `crates/vk-vault/src/lib.rs:434`, `:441-445` | Collecter les erreurs de rollback et les remonter dans l'erreur d'`apply` | à corriger |
| 30 | « Rien n'est écrit sans plan révisable » alors que l'archive brute est écrite dans le coffre dès `Archive` | mineur | `app/ui/src/features/dashboard/Dashboard.tsx:67`, `crates/vk-engine/src/pipeline.rs:301-309` | Reformuler (« seule une copie de l'original est archivée avant revue ») ou déplacer `Archive` après `Review` | à corriger |
| 31 | `est_tokens` non nul pour les pipelines sans LLM et non remis à 0 après `Distill` | mineur | `crates/vk-engine/src/pipeline.rs:296-297`, `crates/vk-queue/src/lib.rs:340` | Inclus dans le correctif #9 | corrigé (ce lot) |
| 32 | Pause thermique : la conversion s'arrête aussi ; `max_concurrent_jobs > 1` sans effet | mineur | `crates/vk-engine/src/vk_watch_handle.rs:48-52` | Laisser tourner les étapes gratuites en régime `Paused` si la charge le permet, ou l'annoncer ; documenter qu'il n'y a qu'un worker | à corriger |
| 33 | Erreurs ignorées : `set_pause` du raccourci / tray, `record_egress` (audit réseau) | mineur | `app/src-tauri/src/lib.rs:313`, `app/src-tauri/src/tray.rs:144`, `crates/vk-engine/src/lib.rs:64-65` | `hub.log("error", …)` | à corriger |
| 34 | Règle `skip` à regex invalide ignorée sans message | mineur | `crates/vk-engine/src/pipeline.rs:243-247` | Valider les regex dans `Profile::validate` | à corriger |
| 35 | `ArchiveOnly` : succès `Applied` avec `last_error` renseigné | mineur | `crates/vk-engine/src/pipeline.rs:402` | Champ `note`/`outcome` distinct de `last_error` | à corriger |
| 36 | Texte d'outil (`NeedsTool`) non borné à `MAX_TEXT` ni nettoyé des `\0` (main) — à vérifier dans `ocr.rs` | mineur | `crates/vk-engine/src/pipeline.rs:261-282` (main), `crates/vk-ingest/src/lib.rs:157-165` | Appliquer la même normalisation que `Registry::convert` | corrigé (ce lot) |

## Annexe — requêtes utilisées (lecture seule)

```sql
SELECT state, stage, COUNT(*), SUM(est_tokens), MAX(attempts) FROM jobs GROUP BY state, stage;
SELECT scope, paused, updated_at FROM pauses;
WITH w AS (SELECT stage FROM jobs WHERE state='queued' ORDER BY updated_at DESC LIMIT 200)
  SELECT stage, COUNT(*) FROM w GROUP BY stage;                     -- 200 × classify
WITH w AS (SELECT state FROM jobs ORDER BY updated_at DESC LIMIT 300)
  SELECT state, COUNT(*) FROM w GROUP BY state;                     -- 208 failed, 91 queued, 1 paused
SELECT n, COUNT(*) FROM (SELECT json_extract(source,'$.path') p, COUNT(*) n FROM jobs GROUP BY p) GROUP BY n;
SELECT key, COUNT(*), SUM(length(value))/1048576 FROM artifacts GROUP BY key;
```
