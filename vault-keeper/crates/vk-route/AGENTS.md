# vk-route

**Rôle** : décision de routage déterministe (premier match gagne) sur le nom ou le début du contenu : `route`, `skip`, `inbox`, `archive_only`, sinon `needs_llm` (le LLM choisira parmi les dossiers autorisés) ou `inbox` si le LLM n'est pas permis.

**Invariants** : pur ; regex bornées en mémoire ; un dossier imposé par un watcher gagne.

**Tests** : `cargo test -p vk-route`
