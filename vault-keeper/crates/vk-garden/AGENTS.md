# vk-garden

**Rôle** : `lint` (champs requis par type, liens cassés, orphelines, hors dossiers autorisés), `autolink_plan` (`AddLink` quand une note mentionne le titre d'une autre), `graph_json` (couleurs par dossier, fusion avec la config existante). Port de `kb/linker.py`, `lint.py`, `graph.py`.

**Invariants** : lecture seule ; toute écriture = `WritePlan` appliqué par `vk-vault` ; idempotent.

**Tests** : `cargo test -p vk-garden`
