# vk-config

**Rôle** : profil utilisateur `profile.toml` (coffres, dossiers autorisés, watchers, fournisseurs, routage, politique LLM, masquage, app), chemins de l'app (`AppPaths`, `VK_HOME`), migrations de version, import de `kb/config.json` (`kb_import`).

**Invariants**
- `Profile::validate()` refuse : ids invalides/dupliqués, dossiers avec traversée, regex invalides, fournisseur `local` hors boucle locale, API distante sans HTTPS, règle `route` vers un dossier non autorisé, **toute valeur ressemblant à une clé** (les secrets vont au trousseau).
- `VaultCfg.git_push` exige `git_backup` (sauvegarde `vk backup` ; le push est un opt-in, ADR 0007).
- Sauvegarde atomique (temp + rename) après validation.
- Données de l'app hors des coffres (dossiers standard de l'OS).

**Étendre** : nouveau champ → struct + `#[serde(default)]` + règle dans `validate()` + test ; changement incompatible → `PROFILE_VERSION` + branche dans `migrate()`.

**Tests** : `cargo test -p vk-config`
