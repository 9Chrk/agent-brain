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

**Tests** : `cargo test -p vk-engine` — bout en bout avec LLM simulé : revue/annulation, règles, injection de prompt, secrets, sensibilité, pause, budget, reprise après crash, export de conversations, plugins, daemon.
