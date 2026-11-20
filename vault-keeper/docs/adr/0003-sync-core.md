# ADR 0003 — Cœur synchrone + threads (écart à l'architecture)
**Contexte** : l'architecture proposait `async_trait` + tokio.
**Décision** : cœur synchrone (std threads, `ureq`), un worker séquentiel. Les appels LLM sont exécutés dans un thread et rendus annulables via `run_cancellable` (la pause coupe un appel en < 1 s, testé).
**Pourquoi** : moins de dépendances (pas de tokio/hyper dans le cœur → `deny.toml` peut bannir `hyper`/`reqwest`), code plus lisible pour les agents. Le débit est limité par le LLM, pas par l'IO.
**Revoir si** : besoin de plusieurs appels LLM en parallèle (ajouter N workers, la file SQLite le permet déjà).
