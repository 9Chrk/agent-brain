# Ajouter une étape de pipeline

**Sans code** : une étape de transformation de texte peut être un plugin WASM (`add-plugin.md`) déclaré dans le pipeline :
```toml
# presets/pipelines/mon-pipeline.toml
name = "mon-pipeline"
stages = ["detect", "convert", "archive", "redact", "route", "distill", "plan", "review", "apply", "garden"]
prompt = "distill"
plugins = ["espaces"]
```
Un watcher l'utilise via `pipeline = "mon-pipeline"` ; le défaut est `app.default_pipeline`.
Les étapes `detect, convert, archive, redact, plan, review, apply` sont obligatoires.

**Nouvelle étape native**
1. `crates/vk-types/src/lib.rs` : variante de `Stage` à sa place dans `Stage::ALL` (+ `as_str`). `uses_llm()` si elle consomme des tokens.
2. `crates/vk-engine/src/pipeline.rs` : un bras dans `run_stage`, idempotent, qui lit/écrit ses artefacts via `self.queue.put_json/get_json`.
3. `just gen-bindings` (le type `Stage` est partagé avec l'UI) et `app/ui/src/components/ui.tsx` (`STAGES`).
4. Test bout en bout dans `crates/vk-engine/src/tests.rs`.

**Checklist** : idempotence (reprise après crash), pas d'écriture hors `WritePlan`, respect de la pause (`VkError::Paused`) et des budgets si elle appelle un LLM.

**Exemple : `classify` (lot D)** — étape optionnelle (hors liste obligatoire) entre `redact` et `route`.
`crates/vk-engine/src/classify.rs` : heuristique déterministe (`vk-route::classify`) puis classeur LLM facultatif
(`[llm.classifier]`, prompt `presets/prompts/classify.md`) ; toute erreur sauf pause ⇒ heuristique conservée. Artefact
`classification` ; `Engine::sensitivity` en tient compte (max, jamais de baisse). Les jobs persistés gardent leur étape
sous forme de chaîne : un job ancien (`route`, `distill`…) reprend normalement ; sans `classify` dans le pipeline, le
routage reste celui de la v0.1. Ajoutée à `ingest-default` et `cours-pdf`.
