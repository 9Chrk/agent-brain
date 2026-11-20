# ADR 0005 — Plugins : wasmi sans import (écart : wasmtime + WASI)
**Décision** : interpréteur `wasmi` (pur Rust), **aucun import** autorisé (pas même WASI), carburant + mémoire bornés, ABI texte → texte.
**Pourquoi** : sandbox par construction plus forte que WASI sans réseau ; wasmtime ajoute ~10 Mo et un JIT. Les performances suffisent pour des transformations de texte.
**Revoir si** : plugins lourds (OCR, embeddings) → wasmtime avec une API hôte explicite.
