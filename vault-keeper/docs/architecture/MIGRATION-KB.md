# Migration `kb/` + `hooks/` (Python) → Vault Keeper (Rust)

Lot F du plan v0.2 (`../../task_plan.md`). Objectif : **un seul système**. Le pipeline
Python (`kb/`, `hooks/*.py`, jobs launchd, `kb/config.json`) est remplacé par `vk`
(CLI + app) et par des hooks Claude Code en shell de quelques lignes qui appellent `vk`.
Le Python reste dans le dépôt, **déprécié**, jusqu'à ce que l'utilisateur valide la
parité sur son Mac ; sa suppression est un commit séparé (voir la PR du lot F).

> Depuis l'ADR dépôt 0001, le Python est rangé sous `legacy/` (`legacy/kb/`, `legacy/hooks/`, `legacy/bin/kb`) ; il tourne encore via les liens `~/.agents/kb/`, `~/.agents/hooks/`, `~/.agents/bin`. Les noms de la colonne « Python » ci-dessous sont les anciens chemins. Les hooks shell sont dans `agent-config/hooks/`.

Légende du statut : ✅ existe déjà en Rust · 🆕 porté dans ce lot · ✂️ abandonné (raison) · 🐚 reste un petit script shell.

## 1. Correspondance des déclencheurs

| Avant (Python / launchd) | Après (Vault Keeper) |
|---|---|
| Hook `Stop` / `PreCompact` / `SessionEnd` → `python -m kb.hook checkpoint` (file SQLite) puis worker | `agent-config/hooks/vk-capture.sh <Event>` → `vk capture --hook --event <Event>` (lit le JSON du hook sur stdin, met un job en file en quelques ms) ; le daemon `vk daemon` / l'app traite la file |
| Hook `PreToolUse` → `hooks/guard.py` | `agent-config/hooks/vk-guard.sh` → `vk guard` (sans ouvrir le profil ni la base) |
| Hook `SessionStart` → `python -m kb.hook session-start` | `agent-config/hooks/vk-session-start.sh` (shell : fichiers de suivi du projet + rappel `vk search`) |
| Hook `PostToolUse` → `hooks/post_tool_format.py` (ruff / prettier) | 🐚 `agent-config/hooks/post-tool-format.sh` (hors périmètre Vault Keeper : formatage de code, aucune note) |
| launchd **ingest** (`~/Inbox-Obsidian`) | watcher `kb-inbox` créé par `vk import-kb-config`, traité par `vk daemon` / l'app |
| launchd **gardener** (horaire) | `vk garden` (et l'étape `garden` de chaque pipeline) ; planification par l'app/daemon |
| launchd **courses** (15 min + modif.) | watcher `mirror = true` + pipeline `cours-sync` (temps réel via `notify`) ; `vk sync <watcher>` en ponctuel |
| launchd **gitbackup** (horaire) | `vk backup` (commit local ; push seulement si `git_push = true` sur le coffre) |
| `kb/config.json` | `profile.toml` via `vk import-kb-config ~/.agents/legacy/kb/config.json` (migration officielle, une fois) |

## 2. Inventaire fonction par fonction

### `kb/vaultlib.py` (bibliothèque commune)

| Fonction | Statut | Équivalent Rust / raison |
|---|---|---|
| `config`, `vault_path`, `vault_names` | ✅ | `vk-config::Profile` (`profile.toml`), `Engine::profile`, `Profile::vault` |
| `log` | ✅ | `EventHub::log` + `tracing` ; audit SQLite (`vk-queue`) |
| `today`, `now_str` | ✅ | `vk-engine` (`today()`), `chrono` |
| `load_state`, `save_state` (JSON dans `kb/state/`) | ✅ | base interne SQLite `vk-queue` (jobs, artefacts, `meta`) |
| `vault_lock` (flock global) | ✅ | verrou par coffre de `vk-vault` (pris par `Vault::apply`) |
| `atomic_write`, `write_if_changed` | ✅ / ✂️ | `vk-vault` écrit atomiquement ; **la réécriture d'une note existante est abandonnée** (règle « jamais de réécriture ») : ajout daté à la place |
| `read` | ✅ | `Vault::read` (dans la jail) |
| `find_secrets`, `scrub`, `_secret_res` | ✅ | `vk-ingest::redact` (motifs intégrés + `[redact] extra_patterns` importés de `secrets_regex`) |
| `split_frontmatter`, `build_frontmatter`, `_yaml_value` | ✅ | `vk-vault::render` |
| `slugify`, `nfc` | ✅ | `vk-plan` / `vk-ingest::title_from_name` (NFC + caractères interdits) |
| `iter_notes`, `resolve_note`, `vault_catalog` | ✅ | `Vault::iter_notes`, `Vault::note_rel`, catalogue passé au prompt (`stage_distill`) |
| `folder_allowed` | ✅ | `Vault::folder_allowed` (dossiers déclarés ; ULBVault : dossiers existants importés) |
| `create_note`, `append_section`, `append_bullet`, `is_duplicate`, `add_index_link` | ✅ | `WriteOp::CreateNote` / `AppendSection` / `AppendBullet` (anti-doublon) / `AddLink`, appliqués par `vk-vault` |

### `kb/llm.py` (connecteur LLM)

| Fonction | Statut | Équivalent |
|---|---|---|
| `call_json_ollama` | ✅ | `vk-llm` fournisseur `flavor = "ollama"` (sortie JSON contrainte par schéma) |
| `call_json_claude`, `_claude_bin` | ✅ | `vk-agents` adaptateur `claude` (bac à sable : outils coupés, cwd vide, env blanc ; `VK_CHILD=1` remplace `KB_CAPTURE_CHILD`) |
| `call_json` (dispatch + mapping haiku/sonnet) | ✅ | `vk_llm::select` (`[llm.routing]` par tâche, repli local, pauses) |
| `status` | ✅ | `vk status`, `vk test-provider`, `vk doctor` |
| `enqueue`, `pending`, `drain` (file JSON) | ✅ | file SQLite `vk-queue` + reprise automatique (`run_until_idle`, `vk retry`, `vk retry --failed`) |
| `LLMUnavailable` | ✅ | `VkError::Paused` / erreurs fournisseur ⇒ job remis en file |

### `kb/queue.py`, `kb/hook.py`, `kb/worker.py`, `kb/capture.py` (capture des sessions)

| Fonction | Statut | Équivalent |
|---|---|---|
| `queue.get_connection`, `init_db`, `fetch_next_job`, `mark_*`, `get_queue_stats` | ✅ | `vk-queue` (jobs, états, tentatives), `vk queue` |
| `queue.enqueue_event` (idempotent par curseur) | 🆕 | `Engine::capture` : curseur par session dans `meta` (`capture:<session>`), avancé seulement après mise en file |
| `queue.last_completed_cursor` | 🆕 | idem (curseur = nombre de lignes du transcript déjà consommées) |
| `hook.handle_checkpoint` | 🆕 | `vk capture --hook` (lit `transcript_path`, `session_id`, `cwd`, `hook_event_name` sur stdin ; jamais d'échec bruyant) |
| `hook.detect_project`, `is_ephemeral`, `_norm` | 🆕 | `vk_ingest::capture::project_of` (remonte jusqu'au `.git`, sans sous-process) |
| `hook.find_project_note` | 🆕 | `vk_plan::capture` (fiche `01-Projets/<projet>`, configurable `[capture] projects_dir`) |
| `hook.get_transcript_cursor`, `update_spool` | 🆕 / ✂️ | curseur 🆕 ; la copie « spool » du transcript est abandonnée : le job conserve le segment déjà rendu et masqué (artefact), pas le transcript brut |
| `hook.handle_session_start` | 🐚 | `agent-config/hooks/vk-session-start.sh` (affichage de contexte ; aucune écriture) |
| `capture._blocks_text`, `parse_transcript`, `user_turn_indices`, `render` / `worker.parse_spool_transcript`, `render_turns` | 🆕 | `vk_ingest::capture` (parseur JSONL, filtres `system-reminder` / `command-*`, rendu tronqué) |
| `capture.process` (seuils, jalons) | 🆕 | `vk_ingest::capture::decide` + seuils `[capture]` du profil (importés de `kb/config.json`) |
| `worker.build_prompt` / `capture.build_prompt` | 🆕 | preset `presets/prompts/capture.md` (générique : « l'utilisateur », aucun nom codé en dur) |
| `worker.SCHEMA_V2` / `capture.SCHEMA` | 🆕 | `vk_types::capture::CaptureOutput` (schéma + validation stricte) |
| `worker.apply_fact`, `capture.apply_facts`, `_review` | 🆕 | `vk_plan::capture::plans_from_capture` (mapping déterministe : runbook, décision d'architecture, fiche projet, préférences) ; **les hypothèses ne sont plus jetées** : elles vont dans `00-Inbox/a-valider` |
| `worker.apply_recap`, `capture.apply_recap` | 🆕 | idem : `05-Sessions/<AAAA-MM>/<date>-<slug>` + lien dans la fiche projet |
| `worker.process_single_job`, `run_worker`, `capture.run_job`, `worker_entry` | 🆕 | job pipeline `capture` traité par le moteur (pause, budget, sensibilité, revue, annulation, undo) |
| `capture.hook_entry` (worker détaché `Popen`) | 🆕 | le hook ne fait que mettre en file ; le daemon/l'app traite (ou `vk capture --now`) |

### Ingestion : `kb/ingest.py`, `kb/convert.py`, `kb/importers/chatgpt.py`

| Fonction | Statut | Équivalent |
|---|---|---|
| `ingest._inbox`, `_move`, `run`, `process_file` | ✅ | watcher (`vk-watch`) + pipeline `ingest-default` ; dédup SHA-256 ; les fichiers sources ne sont plus déplacés (`_traite/`, `_ignore/`) : l'état est dans la file |
| `ingest._sha` | ✅ | empreinte SHA-256 du job |
| `ingest.archive_raw` | ✅ | `Vault::archive_raw` (couche brute immuable `99-Archives/`) |
| `ingest.distill`, `write_distilled`, `run_distill_job` | ✅ | étapes `distill` / `plan` / `review` / `apply` (`DistillOutput::validate`) |
| `ingest.DISTILL_SCHEMA` (`facts` inclus) | ✅ / ✂️ | `DistillOutput` ; l'extraction de faits pendant l'ingestion d'un fichier est abandonnée (elle doublonnait la capture de sessions ; un fichier produit une note) |
| `convert.to_text`, `pdfs_to_text` (Swift PDFKit, `textutil`) | ✅ | `vk-ingest` convertisseurs natifs (PDF `pdf-extract`, docx, odt, html, csv, json) : plus de dépendance macOS-only |
| `chatgpt._load`, `render_conversation`, `_text`, `import_export` | ✅ | convertisseur d'exports ChatGPT / Claude (`converters.rs`), `vk add export.zip` ; règle `import-chatgpt` importée |
| `chatgpt._redact` (e-mails, téléphones) | ✅ | `vk-ingest::redact` |
| `chatgpt.seed_from_export` | ✂️ | spécifique à un ancien import manuel ; la dédup par empreinte suffit |

### Jardinage : `kb/linker.py`, `kb/lint.py`, `kb/graph.py`

| Fonction | Statut | Équivalent |
|---|---|---|
| `linker.collect_targets`, `_linkable`, `link_vault` | ✅ | `vk_garden::autolink_plan` (liens proposés en `WriteOp::AddLink`, annulables) |
| `linker.auto_index` (`00-Index/AUTO-INDEX.md` régénéré) | ✂️ | réécriture d'une note générée ⇒ contraire à « jamais de réécriture » ; l'index est l'écran Coffres / `vk search` |
| `lint.lint_vault` | ✅ / 🆕 | `vk_garden::lint` (champs requis **par type, depuis le profil**, liens cassés, orphelines, hors dossiers) ; 🆕 « sections dupliquées » (ex-`cleaner.deduplicate_body`) |
| `lint.write_report` (`00-Index/QUALITE.md`) | ✂️ | rapport affiché par `vk lint` / écran Audit, jamais écrit dans le coffre |
| `lint.fix_schema` (`kb lint --fix`) | ✂️ | réécrit l'en-tête de notes existantes ; à faire à la main ou par une revue |
| `graph._rgb`, `_group`, `build_groups`, `apply` | ✅ / 🆕 | `vk_garden::graph_json` + `Vault::write_graph_config` ; 🆕 `graph_groups` par coffre, `extra_groups` et `palette` importés |

### Autres modules

| Fonction | Statut | Équivalent |
|---|---|---|
| `cleaner.clean_note_content`, `clean_file`, `main` (réécriture LLM des notes) | ✂️ | réécrit des notes existantes et le corps entier passe par un LLM : contraire aux principes P2/P3 ; remplacé par la détection lint ci-dessous |
| `cleaner.deduplicate_body` | 🆕 | détection « sections dupliquées » dans `vk lint` (rapport seulement) |
| `search.init_search_db`, `index_single_note`, `rebuild_index` | 🆕 | index FTS5 dans la base interne (`vk-queue`), `vk reindex` incrémental (empreintes) |
| `search.sanitize_fts_query`, `search`, `format_search_results` | 🆕 | `vk search <requête> [--vault] [--limit] [--json]` |
| `validators.*` (jsonschema maison) | ✅ | validation typée serde + `validate()` explicites (plus stricte : longueurs, dossiers, chemins) |
| `__main__.garden`, `status`, `drain_queue`, `main` | ✅ | `vk garden`, `vk status`, `vk run`, sous-commandes `vk` |

### `hooks/`

| Script | Statut | Équivalent |
|---|---|---|
| `lifecycle.sh` | 🐚 | remplacé par `vk-capture.sh`, `vk-guard.sh`, `vk-session-start.sh` (un script par événement, sans Python) |
| `guard.py` | 🆕 | `vk guard` — **décision** : sous-commande Rust plutôt que shell. Raisons : les motifs utilisent des assertions (lookaround) que ni `grep -E` ni le `grep` de macOS ne savent faire ; un seul binaire testé (corpus de parité exécuté contre `guard.py`) ; chemin rapide qui n'ouvre ni profil ni base |
| `git_backup_vaults.sh` | 🆕 | `vk backup` (`vk-agents::git::backup` + `sync_remote` opt-in, voir ADR 0007) |
| `watch_courses.py` (`sync_courses`, `parse_course_folder`, `prettify_extracted_text`, `rebuild_hierarchy_mocs`) | ✅ | watcher `mirror = true` + pipeline `cours-sync` (`output = "cours"`, sans LLM) ; `vk sync <watcher> [--run]` en ponctuel ; helpers purs `vk-ingest::courses`, plan `vk-plan::courses`. **Différences assumées** : (1) source modifiée ⇒ **section datée** ajoutée à la fiche (le script la réécrivait) ; (2) MOC de cours / thème / année en **ajout seulement** (créés s'ils manquent, puce `- date : [[note\|titre]]` ajoutée, jamais reconstruits) ; (3) `00-Index/MEMORY.md` n'est plus écrit ; (4) `kb_lock` **et** `vk_lock` : l'opération sur la note verrouillée est sautée (journal), le job reste `Applied` ; (5) frontmatter `created` / `updated` / `vk_job` / `source` (archive) à la place de `synced_at` ; (6) lien « Accueil ULB » seulement si `00-Index/MEMORY.md` existe ; (7) dossier hors des dossiers autorisés du coffre ⇒ boîte de réception (revue) ; (8) deux fichiers de **même contenu** (même empreinte) dans le même coffre ne donnent qu'un job (dédup de la file) |
| `watch_courses.batch_extract_pdfs` (Swift) | ✅ | convertisseur PDF natif |
| `watch_courses.rewrite_internal_links` | ✂️ | les liens `.md` des cours sources sont conservés tels quels ; le jardinage propose les liens |
| `watch_courses.load_state` / `save_state` | ✅ | dédup par empreinte dans la file |
| `auto_obsidian.py` | ✅ | `vk garden` |
| `import_chatgpt.py` | ✅ | `vk add <export.zip>` |
| `post_tool_format.py` | 🐚 | `agent-config/hooks/post-tool-format.sh` (formatage de code, sans rapport avec les coffres) |

## 3. Changements de comportement à connaître

1. **Plus aucune réécriture de note existante** (`write_if_changed`, `lint --fix`, `cleaner`, `AUTO-INDEX`, `QUALITE`, fiches de cours) : une source de cours modifiée ajoute une section datée à la fiche au lieu de la remplacer. Les fiches `kb_lock: true` restent intouchables.
2. **Les hypothèses de la capture** ne sont plus jetées : elles atterrissent dans `00-Inbox/a-valider` (coffre mémoire).
3. **Tout passe par la file** : pause, budgets, revue (`vk review`) et annulation (`vk undo`) s'appliquent aussi à la capture et aux cours.
4. **Push git opt-in** : `vk backup` ne pousse que les coffres marqués `git_push = true` (l'ancien script poussait dès qu'un `origin` existait). Après import, mettez `git_backup = true` / `git_push = true` sur AgentMemory et PersonalVault pour retrouver le comportement d'avant.
5. **`capture.min_confidence` n'est plus utilisé** : l'import le conserve (note d'information) mais vk ne filtre pas sur une confiance ; il se fie au `status` de chaque fait (`confirmed` écrit, `hypothesis` → `00-Inbox/a-valider`).
6. Plus de dépendance macOS (Swift/PDFKit, `textutil`, launchd) : Linux et Windows fonctionnent aussi.

## 4. Bancs de performance (F4)

Voir la section remplie par `scripts/bench-kb.sh` ci-dessous.

<!-- BENCH:START -->
Commande : `scripts/bench-kb.sh 200 5000` (après `just cli`), dans un `HOME` jetable, sans LLM
des deux côtés (Python : Ollama injoignable ; vk : `[llm] policy = "off"`, coffres `never_llm`),
même `kb/config.json` (importé par `vk import-kb-config`). Machine : conteneur Linux x86_64, 4 cœurs,
Python 3.13, vk 0.1.0 (release).

| Banc | Python `kb` | Rust `vk` — avant optimisation | Rust `vk` — après | Rust vs Python |
|---|---|---|---|---|
| Ingestion de 200 fichiers | 0,45 s ¹ | 43,5 s | **3,3 s** | ×0,14 ¹ |
| Lint d'un coffre de 5 000 notes | 4,5 s | 23,3 s | **1,3 s** | **×3,4** |

¹ **Pas comparable à périmètre égal** : sur la config actuelle, `kb ingest` convertit et archive
chaque fichier puis s'arrête sur `KeyError: 'recap_model'` (clé absente de `kb/config.json`,
voir l'inventaire) — aucun routage, aucune note dérivée, aucun état de file. `vk` exécute le
pipeline complet par fichier (détection, dédup SHA-256, conversion, archive, masquage,
routage, plan, application atomique avec `fsync`, journal d'annulation, liens auto) :
≈ 16 ms par fichier, soit bien en deçà du débit d'un dossier surveillé.

Le banc a révélé trois défauts de performance corrigés dans ce lot :
1. lint : chaque lien était résolu en normalisant **toutes** les notes (O(liens × notes)) → index pré-calculé ;
2. liens automatiques : une regex compilée **par titre et par note** (O(notes²) compilations) → recherche de mot entier ;
3. base interne SQLite en WAL avec `synchronous = FULL` (un `fsync` par écriture) → `NORMAL` (sans risque de corruption en WAL).

À refaire sur le Mac de l'utilisateur (`scripts/bench-kb.sh`), idéalement avec Ollama actif des deux côtés.
<!-- BENCH:END -->

## 5. Recette sur le Mac de l'utilisateur (avant suppression du Python)

- [ ] `vk import-kb-config ~/.agents/legacy/kb/config.json --dry-run` : relire coffres, dossiers, couleurs, règles, motifs de secrets, seuils de capture (`kb-inbox` exclut automatiquement `_traite/**` et `_ignore/**`) ; puis sans `--dry-run`.
- [ ] Ajouter le watcher miroir des cours ULB (`mirror = true`, `pipeline = "cours-sync"`, `vault = "ULBVault"`) et activer `git_backup = true` / `git_push = true` sur `AgentMemory` et `PersonalVault` dans `profile.toml`.
- [ ] Désactiver les jobs launchd `com.*.obsidian.*` (`launchctl bootout gui/$UID/<label>`), installer les hooks (`agent-config/hooks/install-vk-hooks.sh`), puis lancer `vk doctor` (vérifie l'absence de coexistence avec `lifecycle.sh` / `launchd`) avant de démarrer l'app ou `vk daemon`.
- [ ] Une session Claude Code de 4+ échanges avec un commit : un récap apparaît dans `AgentMemory/05-Sessions/`, la fiche projet reçoit le lien, et `vk-session-start.sh` (`vk context`) injecte l'index mémoire et l'état de la file au démarrage suivant.
- [ ] Déposer un PDF dans `~/Inbox-Obsidian` ; modifier un PDF de cours : fiche + MOC.
- [ ] `vk search <mot>` retrouve une note connue ; `vk lint ULBVault` tolère `synced_at` sur les anciennes fiches ; `vk backup` pousse AgentMemory.
- [ ] `vk guard` bloque `cat .env` dans une session (mode fail-closed si `vk` est absent).
- [ ] Une semaine d'usage sans régression ⇒ appliquer le commit « suppression » de la PR du lot F.

