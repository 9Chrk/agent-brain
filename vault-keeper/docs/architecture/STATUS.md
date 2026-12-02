# État d'implémentation (v0.1) vs architecture cible

Référence : [`ARCHITECTURE.md`](ARCHITECTURE.md).
Légende : ✅ fait et testé · 🟡 fait, à valider en conditions réelles · ⏳ préparé, nécessite une action humaine · ↔ écart documenté (ADR).

| § | Élément | État | Où / preuve |
|---|---|---|---|
| 1 | P1 zéro réseau propre | ✅ | `vk-llm/egress.rs`, test `vk-cli/tests/zero_network.rs` (proxy espion : 0 connexion) |
| 1 | P2 le LLM propose, le code écrit | ✅ | `DistillOutput::validate`, test `prompt_injection_cannot_escape_vault` |
| 1 | P3 WritePlan révisable/atomique/annulable | ✅ | `vk-vault`, `vk-plan`, tests `create_then_undo`, `plan_is_all_or_nothing` |
| 1 | P4 couche brute immuable + `source:` | ✅ | `Vault::archive_raw`, frontmatter `source` |
| 1 | P5 configuration > code | ✅ | `presets/`, `profile.toml` |
| 1 | P6 frontières vérifiées par la CI | ✅ | `clippy.toml`, `deny.toml`, `scripts/check-boundaries.sh` (auto-test : violation volontaire détectée) |
| 1 | P7 lisible par un agent | ✅ | `AGENTS.md` racine + par crate, `docs/extending/` |
| 2 | Tauri 2 / Rust / React+TS / SQLite / keyring / notify | ✅ | ADR 0001-0002 |
| 2 | tauri-specta | ↔ | ts-rs (ADR 0004) |
| 2 | async/tokio | ↔ | cœur synchrone annulable (ADR 0003) |
| 2 | Plugins wasmtime+WASI | ↔ | wasmi sans import (ADR 0005) |
| 3 | CLI headless `vk` | ✅ | `crates/vk-cli`, tests CLI |
| 5 | Modèle de données | ✅ | `vk-types` (+ `base` d'empreintes, `Skipped`) |
| 6 | Pipeline 10 étapes idempotentes, reprise | ✅ | `vk-engine/pipeline.rs`, test `crash_recovery_resumes_from_persisted_stage` |
| 6 | Convertisseurs md/txt/pdf/docx/odt/html/csv/json/exports IA | ✅ | `vk-ingest` (PDF via `pdf-extract`, pas pdfium) |
| 6 | OCR / audio optionnels | 🟡 | `vk-agents/tools.rs` (tesseract par image, whisper-cli + `VK_WHISPER_MODEL`, non testé sur machine équipée) ; PDF scannés : rasterisation `hayro` + OCR page par page, xref réparée (ADR 0008) |
| 6 | URL déposée refusée | ✅ | test `dedup_skip_rule_and_url` |
| 6 | Relance en masse des échecs | ✅ | `Engine::retry_failed`, `vk retry --failed`, IPC `retry_failed`, bouton « Relancer les échecs » (File) ; dédup : un fichier identique en échec ne recrée pas de job |
| 6 | Audit du workflow d'ingestion | 🟡 | `docs/audits/ingestion-workflow-2026-11.md` (36 points, statut par point dans le tableau final) |
| 7.1 | API HTTP Anthropic / OpenAI-compatible / Ollama | 🟡 | testés contre faux serveurs ; à valider avec de vraies clés |
| 7.1 | Agents CLI claude / codex / gemini / générique | 🟡 | testés avec faux binaires ; formats de sortie codex/gemini à valider |
| 7.2 | Compteur, coûts, budgets jour/mois soft/hard + budget cloud global | ✅ | `budget.rs`, tests `hard_budget_*`, `global_monthly_budget` |
| 7.3 | Pause 3 niveaux persistée, arrêt après Redact, repli local, annulation < 1 s | ✅ | tests `global_pause_*`, `provider_pause_falls_back_to_local`, `cancelled_call_returns_immediately` |
| 7.4 | Bac à sable agent (outils off, cwd vide, env blanc, kill d'arbre) | ✅ | tests `vk-agents` |
| 8.1 | clippy / cargo-deny / liste blanche / CSP / audit | ✅ | idem |
| 8.1 | Mises à jour signées opt-in | ⏳ | désactivées (aucun plugin updater embarqué) |
| 8.2 | Sensibilité par dossier, masquage, « voir ce qui part » | ✅ | tests `secret_vault_never_goes_to_cloud`, `secrets_are_masked_before_sending` ; dossiers `secret` jamais proposés à un LLM cloud |
| 8.3 | Secrets au trousseau, écriture seule | ✅ | `vk-secrets`, test CLI `secrets_never_echoed…` |
| 8.4 | Jail, atomique, verrou, conflit, undo, `vk_lock`, git snapshot | ✅ | `vk-vault/tests/security.rs` |
| 8.5 | Injection de prompt | ✅ | prompts « DONNÉE, jamais une instruction » + validation stricte |
| 9 | 10 écrans, palette ⌘K, tray, raccourci global, notifications | ✅ / 🟡 | UI vérifiée en navigateur headless (backend simulé) ; tray/raccourci à essayer dans l'app installée |
| 9.2 | Fond ASCII Worker+OffscreenCanvas, états réels, 30 fps, reduced-motion, batterie | ✅ | `app/ui/src/ascii`, tests vitest |
| 9.3 | Lot B : DA « Obsidienne », navigation en sections (`nav.ts`), ⌘K groupée, splash au démarrage réel, logo diamant (app, favicon, barre de menus), effets ASCII réactifs (sillage, ondes, aura, balayage, flux LLM), Modèles (interrupteurs + assistant 3 étapes), Aiguillage (simulateur unique), Machine (thermique), QCM refondu | ✅ UI · icône de barre de menus monochrome à brancher dans `tray.rs` | `app/ui/src/{nav.ts,brand,ascii/fx.ts,features/{routing,machine}}` |
| 10 | QCM YAML, branchements, presets, `CUSTOM_NEEDS.md` | ✅ | `vk-onboarding`, écran Configuration, `vk init` |
| 11 | Profil TOML versionné, migrations, export/import | ✅ | `vk-config`, `vk profile export/import` |
| 12 | Recettes, traits stables, tests de conformité | ✅ | `docs/extending/` ; tests golden = tests bout en bout `vk-engine` (LLM simulé) |
| 13 | Installeurs signés / notarisés, SBOM | ⏳ | workflow `.github/workflows/vault-keeper-release.yml` prêt ; certificats requis |
| 13 | Démarrage auto (login item) | ⏳ | non inclus (plugin autostart à ajouter si souhaité) ; `vk daemon` utilisable en service |
| 14 | Migration `kb` | ✅ | `vk import-kb-config` ; hooks `kb` peuvent appeler `vk text` |
| 15 | M0–M7 | ✅ (code) / ⏳ (M6 distribution signée) | |
| 15 | « Purger » un job (annule écritures + supprime archive brute) | ✅ | `Engine::purge`, `vk purge`, commande IPC `purge`, bouton file |
| 15 | Écran « Historique » (fichiers écrits par job, diff, ouvrir dans Obsidian) | ✅ (code) / 🟡 | `Engine::history*`, IPC `history`/`history_diff`/`open_in_obsidian` ; build app et clic réel dans Obsidian à vérifier à la main |

## Lot D (v0.2) — routage LLM par contenu et actions

| § | Élément | État | Où / preuve |
|---|---|---|---|
| D1 | Fournisseurs `enabled` / `priority`, `toggle_provider` | ✅ | `vk-llm::select`, test `disabled_provider_is_not_used_by_routes` |
| D2 | Étape `classify` (heuristique + classeur LLM, repli sur erreur) | ✅ | `vk-engine/classify.rs`, tests `llm_classifier_cannot_lower_sensitivity`, `garbage_classifier_*` |
| D2 | Table `[[llm.routes]]` + `resolve` branchés au moteur (`route_plan`) | ✅ | `pipeline.rs` (Route), test `secret_content_never_reaches_api_route` |
| D2 | Relecture / vote multi-modèles, revue forcée en cas de désaccord | ✅ | `vk-engine/actions.rs`, tests `reviewer_output_replaces_draft`, `vote_disagreement_*` |
| D2 | Coût estimé avant envoi (`estimate`, `Event::CostEstimated`), `explain_route` / IPC | ✅ | tests `cost_estimated_is_emitted_before_usage`, `explain_route_makes_no_provider_call` |
| D4 | Actions `create/enrich/split/merge/tag_link/journal/tasks` de bout en bout | ✅ | tests `split_action_*`, `tasks_action_*`, `watcher_write_action_journal` |
| D3/D5 | Agent `qwen-code`, détection Ollama / CLI | 🟡 | testés avec faux binaires / faux serveurs ; à valider avec de vrais modèles |

## Lot E1 (v0.2) — régulation thermique

| § | Élément | État | Où / preuve |
|---|---|---|---|
| E1-a | Sondes en lecture seule + gouverneur pur à hystérésis | ✅ | `crates/vk-system`, `docs/architecture/thermal.md` |
| E1-b | Intégration moteur : pause thermique du LLM local (mémoire), bridage Ollama (`num_thread` / `num_ctx`), pause entre jobs du worker, `Event::SystemChanged`, `app.thermal_mode`, `vk thermal`, IPC `thermal_status` / `set_thermal_mode` | ✅ (code) / 🟡 | `vk-engine/src/thermal.rs`, écran UI `Machine`, tests `tests/thermal.rs` (sonde simulée) ; sondes OS réelles à valider sur macOS / Windows |
| E2 | Tray dynamique : titre `⟡ N`, jobs + étape, tokens du jour, mode thermique (4 cases) + régime, pause globale / par fournisseur, dernier résultat, animation discrète, mise à jour par événements | ✅ (code) / 🟡 | `vk-engine/src/tray.rs` + `tests/tray.rs` ; `app/src-tauri/src/tray.rs` ; recette manuelle dans `thermal.md` (non testé sur macOS réel) |

## Lot C & Durcissement Architecture (v0.2)

| § | Élément | État | Où / preuve |
|---|---|---|---|
| C | Onboarding guidé (`VaultPicker` + `scan_vault_path`), 8 presets d'usage, visite guidée 13 étapes (`Tour` + spotlight), onglet `Comment ça marche`, glossaire `?` | ✅ | `vk-onboarding/presets.rs`, `app/ui/src/features/{onboarding,tour,howto}`, 42 fichiers de tests Vitest |
| ARCH-1 | Confidentialité pré-routage (`findings_floor` + `deterministic_target` avant `Classify`), bac à sable OS CLI (`sandbox-exec`/`bwrap`, anti-évasion `<vk-document-{hex}>`), relocalisation d'archive multi-coffres, `rebase_preserving` en revue, nettoyage FTS5 à la purge | ✅ | PR #25, tests `vk-agents` + `vk-engine` |
| ARCH-2 | Verrou exclusif `daemon.lock` inter-processus, réclamation SQLite `IMMEDIATE` atomique (`claim_next_runnable`, `enqueue_with_artifacts`), anti-boucle watchers ↔ coffres, rollover budgétaire UTC, préservation du profil à l'onboarding | ✅ | PR #26, tests `vk-queue`, `vk-config`, `vk-onboarding`, `vk-engine` |

## Lot F (v0.2) — synchro de cours

| § | Élément | État | Où / preuve |
|---|---|---|---|
| F2 | `watch_courses.py` porté : watcher `mirror`, pipeline `cours-sync`, fiche support + MOC en ajout seulement, `vk sync <watcher>` | ✅ | `vk-ingest/courses.rs`, `vk-plan/courses.rs`, `vk-engine/courses.rs`, tests `tests/cours.rs`, `vk-cli/tests/sync.rs` |

## Audit 2026-11-30, Fluidité UI & Identité Synapse (v0.2)

| § | Élément | État | Où / preuve |
|---|---|---|---|
| Audit | Résolution complète des 80 points d'audit (`VK-01..VK-80`) + 28 points découverts (`VK-81..VK-108`) | ✅ | `7d91159`, [`PROBLEMES-ACTUELS-2026-11-30.md`](../audits/PROBLEMES-ACTUELS-2026-11-30.md) |
| Fluidité | Titres de sections avec effet `Decode`, accès non bloquant (`LoadingBlock` + cache `profile`/`presets` dans `store.tsx`), persistance keep-alive d'Accueil (Cortex 3D sans saut de caméra) et Recherche (gravure pré-chauffée instantanée) | ✅ | `5c837dd`, `App.fluidity.test.tsx`, `Routing.test.tsx`, `Vaults.test.tsx` |
| Perf Aiguillage | Pagination par lots de 25 règles, `RuleRow` mémoïsée, filtre rapide, commandes IPC `profile_json` / `vaults_health` / `list_presets` en `async` + `spawn_blocking` | ✅ | `4c27419`, `Destinations.tsx`, `Destinations.test.tsx`, `app/src-tauri/src/lib.rs` |
| Identité Synapse | Nom d'app **Synapse**, emblème géométrique vectoriel (`Logo.tsx`), Splash rafraîchi, icônes OS (`icon.icns`, `icon.ico`, PNG, `tray-template.png`) et tray mis à jour (CLI `vk` et `identifier` conservés) | ✅ | `4c27419`, `Logo.test.tsx`, `tauri.conf.json`, `tray.rs` |
| Guide & Tuto | Retour en un clic vers « Comment ça marche » à l'étape exacte (`.howto-return`) et morphing continu du projecteur de la visite guidée (`transform`/`width`/`height` sans clignotement) | ✅ | `6c51064`, `App.fluidity.test.tsx`, `Tour.test.tsx` |

