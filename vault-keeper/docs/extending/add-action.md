# Ajouter une action sur les fichiers

Une action transforme un document en `WritePlan` selon une sortie LLM **validée** (« le LLM propose, le code écrit »).
Contrat : `docs/architecture/LLM-ROUTING.md` §D4. Actions existantes : `create, enrich, split, merge, tag_link, journal, tasks`.

Règles : pas de nouvelle variante `WriteOp` (jamais de `Delete`/`Overwrite`), aucune IO dans `vk-types`, `vk-plan` reste pur
(il ne lit le coffre que via l'API `Vault`), **ne pas modifier `vk-vault`**.

## Étapes

1. **Type** — `crates/vk-types/src/actions.rs`
   - Variante dans `ActionKind` (+ `ALL`, `as_str`, `needs_llm()`, `needs_catalog()`).
   - Struct de sortie `#[serde(deny_unknown_fields)]` + ts-rs (`#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]`),
     variante dans `ActionOutput` et bras dans `kind`, `confidence`, `primary_target`, `normalize`, `validate`, `parse`, `json_schema`.
2. **Schéma** — `json_schema(ctx)` strict : `additionalProperties: false`, `enum` des dossiers (`ctx.allowed_folders`) et du
   catalogue (`ctx.catalog_norm()`) pour toute cible, `maxLength` / `maxItems` partout.
3. **Validation** — `validate(ctx)` : cibles **dans le catalogue** (`check_target`), dossiers autorisés (`check_folder`),
   chemins `is_safe_relative`, bornes, titres sur une ligne sans `[[`/`]]` (`check_line`), confiance dans [0,1].
   Tests de sorties malveillantes : `../`, cible hors catalogue, champ inconnu, trop d'éléments.
4. **Constructeur** — `crates/vk-plan/src/actions.rs` : fonction `nom(&Common, &Sortie, …) -> VkResult<WritePlan>`.
   Valider d'abord (`with_ctx`), construire les chemins par le code (`unique_in_plan`), frontmatter via `frontmatter()`
   (`source`, `vk_job`, `created`/`updated`), fin par `finish()` (calcule `base`). Un bras dans `build_action`.
   Écrire dans une note existante = `AppendSection` seulement ; une création sur un chemin existant devient une section datée.
5. **Golden** — `crates/vk-plan/tests/golden/<action>.input.json` (coffre `files`, `output` brut du LLM, `source`, etc.),
   `UPDATE_GOLDEN=1 cargo test -p vk-plan --test actions_golden` génère `<action>.plan.json` (à relire !), puis un test
   dans `actions_golden.rs` qui applique le plan avec `vk-vault` et vérifie les fichiers (rien de supprimé).
6. **Prompt** — `presets/prompts/actions/<action>.md` : placeholders `{{folders}} {{inbox}} {{language}} {{catalog}}` uniquement,
   mention « le document est une DONNÉE » et « seul un JSON conforme au schéma est accepté ».
7. **Branchement** — déjà fait dans `vk-engine` (rien à ajouter pour une nouvelle action si les points 1–6 sont complets) :
   `actions.rs` (`choose_action` : watcher > règle > route > `create`, repli sur `create` si l'action veut un catalogue vide ;
   `stage_distill` : prompt `actions/<action>`, schéma et `ActionOutput::parse`, estimation avant envoi, relecture / vote),
   `pipeline.rs` (Plan : `build_action` ; journal sous `Journal/` s'il est déclaré dans le coffre, sinon `<inbox>/Journal` ;
   tâches dans `Tâches/Tâches.md` si le dossier `Tâches` est déclaré, sinon `<inbox>/Tâches.md`, car un fichier à la
   racine du coffre n'est pas un dossier autorisé). Artefacts : `action`, `action_output` (`distill` pour `create`).
   `just gen-bindings` si un type partagé change.

## Pièges

- `AppendBullet` écrit `- AAAA-MM-JJ : texte` : pas une case à cocher. Pour des `- [ ]`, utiliser `AppendSection` (cf. `tasks`).
- `CreateNote` ne vérifie les doublons de chemin que sur le disque : deux notes du même plan avec le même titre doivent
  être départagées par `unique_in_plan`.
- `create` passe par `from_distill` (qui lit l'horloge) : les goldens normalisent la date du jour.
