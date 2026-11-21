# vk-engine

**Rôle** : orchestrateur. `Engine::open` (profil, base, reprise), `submit_file/bytes/text`, `run_once/run_until_idle`, `process` (étapes dans `pipeline.rs`), pause 3 niveaux (`set_pause`, jetons d'annulation hiérarchiques), budgets (`budget.rs`), prompts (`prompts.rs`), revue (`preview`, `prompt_of`, `approve`, `reject`, `send_to_inbox`), annulation (`undo_job`, `undo_since_hours`), jardinage, daemon (watchers + worker), bus d'événements (`EventHub`).

**Invariants**
- Ne fait ni réseau ni écriture directe (délègue).
- En pause globale, l'ingestion s'arrête **après `Redact`** (gratuit) ; rien ne consomme de tokens.
- Les dossiers `secret` ne sont jamais proposés à un LLM non local ; un contenu `secret` n'y part pas.
- Refus de sécurité (jail, sensibilité, egress) : jamais retentés automatiquement.
- Pipelines : `detect, convert, archive, redact, plan, review, apply` obligatoires.

- **Recherche** (`search.rs`) : `reindex(vault?)` incrémental (sha256, notes supprimées retirées, lecture seule du coffre), `search(query, vault?, limit)` avec indexation paresseuse si vide ; index mis à jour après `Apply` (best effort).

**Tests** : `cargo test -p vk-engine` — bout en bout avec LLM simulé : revue/annulation, règles, injection de prompt, secrets, sensibilité, pause, budget, reprise après crash, export de conversations, plugins, daemon.
