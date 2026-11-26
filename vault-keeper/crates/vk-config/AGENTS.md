# vk-config

**Rôle** : profil utilisateur `profile.toml` (coffres, dossiers autorisés, watchers, fournisseurs, routage, politique LLM, masquage, app), chemins de l'app (`AppPaths`, `VK_HOME`), migrations de version, import de `kb/config.json` (`kb_import`).

**Invariants**
- `Profile::validate()` refuse : ids invalides/dupliqués, dossiers avec traversée, regex invalides, fournisseur `local` hors boucle locale, API distante sans HTTPS, règle `route` vers un dossier non autorisé, **toute valeur ressemblant à une clé** (les secrets vont au trousseau).
- `VaultCfg.git_push` exige `git_backup` (sauvegarde `vk backup` ; le push est un opt-in, ADR 0007).
- Sauvegarde atomique (temp + rename) après validation.
- Données de l'app hors des coffres (dossiers standard de l'OS).

**Étendre** : nouveau champ → struct + `#[serde(default)]` + règle dans `validate()` + test ; changement incompatible → `PROFILE_VERSION` + branche dans `migrate()`.

**Profil v2** : `ProviderCfg.enabled` (défaut true) et `priority` (défaut 100, plus petit = d'abord) ; migration v1→v2 = simple bump de version.

**Thermique (E1)** : `app.thermal_mode` (`ThermalMode` de `vk-types`, défaut `balanced`, `#[serde(default)]` : un ancien profil se charge sans le champ).

**Tests** : `cargo test -p vk-config`

**Routage par contenu (D2)** : `llm_route.rs` — `[llm.classifier]`, `[[llm.routes]]` (`LlmRoute`, `RouteWhen`, `OneOrMany`, `RouteReview`), `write_action` sur watchers/règles ; validé par `validate_llm_routes`.

`WatcherCfg.mirror` : branché dans `vk-engine` (routage miroir, voir son `AGENTS.md`) ; exclusif avec `folder`.

**Multi-coffres** (`vaults.rs`) : l'app gère N coffres indépendants, un coffre = une config.
- `Profile.default_vault` (optionnel) : reçoit le dépôt « Automatique » sans règle, le texte, la CLI ; absent ⇒ premier coffre (`default_vault_id()`).
- Surcharges par coffre : `VaultCfg.llm_policy`, `llm_routing`, `note_types` ; `Profile::for_vault(id)` donne le profil effectif (utilisé par `vk-engine::profile_for(job)` et le lint).
- `detect_vaults(profile, dir)` : lecture seule, un niveau — `vault` / `parent { vaults }` / `none` ; repère les coffres déjà enregistrés.
- `add_vault`, `rename_vault` (cascade : dossiers suivis, règles, capture, défaut), `remove_vault` (refusé tant qu'une source y mène) : **profil seul**, jamais de fichier de coffre touché. `Engine::rename_vault` renomme aussi la base (`Queue::rename_vault`).
- `normalize_vault_path` : `~/…` sous le dossier personnel, répare la saisie `~/Users/moi/…`.
