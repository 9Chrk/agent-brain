# vk-queue

**Rôle** : base interne SQLite (WAL) : jobs + états, artefacts par étape (reprise), pauses persistées, usage (tokens/coût), journal d'annulation, audit réseau.

**Invariants**
- Requêtes paramétrées uniquement (test d'injection SQL).
- Jamais de secret ni de contenu envoyé à un fournisseur (l'audit garde un hash).
- `recover()` remet en file les jobs `running` sous le verrou exclusif du moteur. Les intentions d'écriture sont rapprochées des fichiers avant la reprise.
- `reserve_budget` arbitre les appels LLM dans une transaction immédiate. `settle_budget` remplace la réservation par l'usage mesuré dans une seule transaction.
- Déduplication par contenu (sha256) + coffre.

- **Recherche** (`search.rs`) : FTS5 `notes_fts` + `notes_fts_meta` (empreintes) dans la base interne, jamais dans un coffre. API `index_note`, `remove_missing`, `indexed_count`, `search` ; `sanitize_fts_query` : saisie libre sans erreur de syntaxe. Score = -bm25 (grand = meilleur), titre x5, tags x2. Index reconstructible.

**Étendre** : nouvelle table → `SCHEMA` (+ `SCHEMA_VERSION` si incompatible).

**Tests** : `cargo test -p vk-queue`

- Déduplication : un job `failed`/`skipped` de même sha + coffre est renvoyé (pas de recréation à chaque scan) ; seul `cancelled` (dont purgé) libère le contenu. `next_free_runnable()` (étapes avant `Classify`, sans fenêtre) et `list_all_in_state(état)` alimentent le moteur.

La relance compare l’état et l’étape courants au job lu par le moteur.
`update_retry` enregistre la transition et le contenu brut restauré dans la
même transaction SQLite.
