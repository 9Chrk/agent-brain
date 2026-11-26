# vk-plan

**Rôle** : étape `Plan` — transforme une décision (règle) ou une sortie LLM **validée** en `WritePlan` : chemin construit par le code (slug unique), frontmatter (`title`, `type`, `tags`, `source` → archive brute, `vk_job`…), liens filtrés sur les notes existantes, `base` = empreintes pour détecter les modifications concurrentes. `redirect_to_inbox`, `rebase`.

**Tests** : `cargo test -p vk-plan`

**Invariant** : `from_distill` re-valide la sortie (stricte) ; l’artefact `distill` stocké par `vk-engine` est déjà normalisé (`DistillOutput::normalize`).
