# vk-queue

**Rôle** : base interne SQLite (WAL) : jobs + états, artefacts par étape (reprise), pauses persistées, usage (tokens/coût), journal d'annulation, audit réseau.

**Invariants**
- Requêtes paramétrées uniquement (test d'injection SQL).
- Jamais de secret ni de contenu envoyé à un fournisseur (l'audit garde un hash).
- `recover()` remet en file les jobs `running` après un crash.
- Déduplication par contenu (sha256) + coffre.

**Étendre** : nouvelle table → `SCHEMA` (+ `SCHEMA_VERSION` si incompatible).

**Tests** : `cargo test -p vk-queue`
