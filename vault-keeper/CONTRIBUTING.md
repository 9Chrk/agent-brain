# Contribuer

1. Lire [AGENTS.md](AGENTS.md) (règles + table « je veux X → je modifie Y ») puis l'`AGENTS.md` du crate concerné.
2. Préférer, dans l'ordre : **configuration** (`profile.toml`) → **recette** (`presets/`) → **plugin WASM** → **code**.
3. Chaque recette de `docs/extending/` donne les fichiers exacts, un squelette, le test à écrire et une checklist sécurité.
4. Avant une PR : `just lint && just test` (et `just gen-bindings` si un type partagé change).
5. Commits : `type(portée): message` (`feat(vk-ingest): epub`), en français.
6. Toute décision d'architecture → un ADR dans `docs/adr/`.

Un changement qui ajoute du réseau, une écriture de fichier, un sous-process ou un accès aux secrets hors du crate propriétaire sera refusé par la CI : c'est voulu.
