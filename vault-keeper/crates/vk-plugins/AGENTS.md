# vk-plugins

**Rôle** : hôte WebAssembly (`wasmi`) pour des transformations texte → texte exécutées après `redact`.

**Sandbox par construction** : aucun import autorisé (ni WASI, ni FS, ni réseau, ni horloge), carburant borné (boucle infinie ⇒ arrêt), mémoire ≤ 64 Mo, sortie bornée et vérifiée, permissions déclarées (`text` seulement). La sortie repasse par le masquage des secrets.

**ABI** : `memory`, `vk_alloc(i32)->i32`, `vk_process(i32,i32)->i64` (ptr<<32|len). Exemples : `plugins/majuscules`, `plugins/espaces`.

**Étendre** : `docs/extending/add-plugin.md`.

**Tests** : `cargo test -p vk-plugins`
