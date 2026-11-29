# vk-engine

**Rôle** : orchestrateur. `Engine::open` (profil, base, reprise), `submit_file/bytes/text`, `run_once/run_until_idle`, `process` (étapes dans `pipeline.rs`), pause 3 niveaux (`set_pause`, jetons d'annulation hiérarchiques), budgets (`budget.rs`), prompts (`prompts.rs`), revue (`preview`, `prompt_of`, `approve`, `reject`, `send_to_inbox`), annulation (`undo_job`, `undo_since_hours`), jardinage, daemon (watchers + worker), bus d'événements (`EventHub`). Fournisseurs : `toggle_provider(id, enabled)` (profil sauvegardé, effet immédiat), `detect_llms()` (Ollama loopback + agents CLI du PATH).

**Invariants**
- Ne fait ni réseau ni écriture directe (délègue).
- En pause globale, l'ingestion s'arrête **après `Redact`** (gratuit) ; rien ne consomme de tokens.
- Les dossiers `secret` ne sont jamais proposés à un LLM non local ; un contenu `secret` n'y part pas.
- Refus de sécurité (jail, sensibilité, egress) : jamais retentés automatiquement.
- Pipelines : `detect, convert, archive, redact, plan, review, apply` obligatoires.
- `purge(job)` (« Purger ») : annule les écritures du job (`undo`), supprime l'archive brute (`purge_raw_archive`), laisse les notes modifiées depuis (`PurgeReport.kept`) ; job `Cancelled` + `last_error` « purgé… » ; `retry` le refuse.
- `history.rs` : `history(limit)` (jobs Applied/Failed/Cancelled + fichiers réellement écrits, lus dans le journal d'annulation ; un job purgé n'a plus de fichiers), `history_diff(job, path)`, `obsidian_url_for(job, path)`. Tout `path` doit figurer dans le journal du job (sinon refus) ; lecture seule, l'ouverture du lien est faite par le shell applicatif.
- Lot D : `classify.rs` (étape `Classify`, artefact `classification`, jamais d'échec du job sauf pause), `actions.rs` (`choose_action`, `stage_distill` par action, estimation avant envoi `estimate` + `Event::CostEstimated`, relecture/vote `review` + `force_review`, `explain_route` sans aucun appel LLM). Artefacts : `classification`, `route_plan`, `action`, `action_output`, `estimate`, `review`, `force_review`. Double garde de sensibilité : `resolve` (vk-llm) puis `ProviderKind::allows` avant chaque appel ; le routage est recalculé avec la sensibilité du dossier choisi par une règle.
- La pause globale arrête les jobs avant `Classify` (étapes gratuites : jusqu'à `Redact`). `Classify` est optionnelle dans un pipeline.
- Régulation thermique (Lot E1, `thermal.rs`, voir `docs/architecture/thermal.md`) : `Engine` porte un gouverneur `vk-system` + une sonde (`NullProbe` par défaut ; `set_system_probe`, `thermal_tick_at(ms)` pour les tests, `spawn_thermal` pour l'app et `vk daemon`, **pas** `spawn_daemon`). La pause thermique du LLM local est en mémoire, fusionnée dans `paused_providers()` (jamais persistée, jamais un `PauseScope`) ; les appels en cours finissent, jamais de repli silencieux vers le cloud ; la sortie de `Paused` remet les jobs en file. `LlmRequest.local` (`num_thread`/`num_ctx`) n'est posé que pour un fournisseur local ; le worker du daemon applique `cooldown_ms` / `max_concurrent_jobs`. `thermal_status`, `set_thermal_mode` (persiste `app.thermal_mode`), `Event::SystemChanged`.

- Tray (Lot E2, `tray.rs`) : `tray_summary()` (lecture seule : jobs `Running`/`Queued` limités à 5 + total, tokens du jour tous fournisseurs, mode/régime, pauses globale / par fournisseur / thermique, dernier résultat Applied/NeedsReview/Failed) et fonctions pures `tray_title`, `stage_label`, `mode_label`, `regime_label`, `format_tokens`. Le shell Tauri ne contient aucune logique.

- **Recherche** (`search.rs`) : `reindex(vault?)` incrémental (sha256, notes supprimées retirées, lecture seule du coffre), `search(query, vault?, limit)` avec indexation paresseuse si vide ; index mis à jour après `Apply` (best effort).

**Sauvegarde** : `Engine::backup(vault, push)` (`backup.rs`) : coffres `git_backup`, push seulement si `git_push` et si le périmètre ne contient aucune source marquée `secret`. L'envoi est tracé dans l'audit réseau. Le démon planifie uniquement les sauvegardes locales.

**Reprise** : le moteur prend un verrou partagé pendant le traitement et un verrou exclusif avant de récupérer les jobs. `Apply` et `Garden` écrivent leur intention dans SQLite avant de modifier le coffre. La reprise restaure uniquement les versions qui correspondent aux empreintes de cette intention. Une modification extérieure est signalée comme conflit.

**Budget** : les appels passent par `call_budgeted`. Les plafonds comparent des estimations et des réservations partagées entre processus. Une réservation abandonnée expire après une heure. Selon le fournisseur, des usages peuvent être facturés sans réponse exploitable.

**Tests** : `cargo test -p vk-engine` — bout en bout avec LLM simulé : revue/annulation, règles, injection de prompt, secrets, sensibilité, pause, budget, reprise après crash, export de conversations, plugins, daemon.

**Synchro de cours** (`courses.rs`) : watcher `mirror = true` ⇒ `Route` pose `watcher.mirror` (dossier = dossier source relatif à la racine, NFC ; `Inbox` si hors racine / racine / dossier non autorisé) ; pipeline `output = "cours"` (`presets/pipelines/cours-sync.toml`, sans LLM, `route` et `plan` requis) ⇒ `Plan` = `vk-plan::courses` (repli sur le plan générique si la décision n'est pas `Route`) ; `Engine::sync_watcher(id)` → `SyncReport` (réutilise `vk_watch::initial_scan`, déduplication par empreinte de la file). Tests : `tests/cours.rs`.

**OCR / outils locaux** (`ocr.rs`, ADR 0008) : branche `NeedsTool` de `Convert`. Un PDF est rasterisé depuis l'artefact `raw` (`PdfRaster`) puis OCRisé page par page (`[page N]`, meta `pages_ocr`, `ocr_tronque`) ; bornes `vk_ingest::pdf::limits` (pages, échéance, délai par page), annulation entre les pages, page en échec notée sans faire échouer le document, aucune page lisible ⇒ erreur claire. Tesseract absent ⇒ job `Skipped` + commande d'installation. `ocr_pdf_pages` prend l'OCR en closure (tests sans tesseract).

**Fiabilité de la file** : `retry_failed()` relance les jobs `Failed` + les `Skipped` faute d'outil (`vk_agents::tools::is_tool_missing`), hors purgés, `attempts = 0`, étape conservée ; `retry` accepte ces `Skipped`. En pause globale, `run_free_stages_once` utilise `Queue::next_free_runnable` (pas de famine) ; `requeue_paused_jobs` ne remet pas en file un job dont la pause globale / de source tient encore. L'OCR utilise `cancel_token_for_tools` (annulé par cancel/purge du job, pas par la pause). Une erreur à `Convert` n'est jamais réessayée. `est_tokens` = `estimate_pipeline_tokens` (borné par `max_input_chars`/4 + sortie/2 + classify, 0 sans étape LLM, 0 après `Distill`).

Une tentative consommée compte comme un progrès pour `run_until_idle`. Les erreurs
LLM persistantes d’un job épuisent leurs trois essais et le moteur passe au
suivant. Un échec d’établissement de connexion met le fournisseur en pause
persistante. Les jobs qui en dépendent attendent la reprise. Le classifieur
conserve son repli heuristique et la sélection peut encore utiliser un fournisseur
de repli autorisé. Les jobs ignorés faute d’outil conservent leur brut avant
l’archivage. Les jobs antérieurs peuvent le récupérer depuis l’original si son
empreinte SHA-256 correspond. La récupération et la remise en file sont atomiques.
