# ADR 0002 — Cœur Rust natif, `kb` Python non embarqué
**Décision** : cœur en crates Rust ; le pipeline Python `kb/` reste indépendant (il peut devenir client via `vk text` / `vk add`). Pas de sidecar PyInstaller.
**Conséquences** : un seul binaire signé ; frontières vérifiées à la compilation ; la logique de `kb/vaultlib.py` a été portée dans `vk-vault::render` (mêmes règles d'ajout daté / anti-doublon).
