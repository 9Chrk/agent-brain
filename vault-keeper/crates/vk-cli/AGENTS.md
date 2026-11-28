# vk-cli (`vk`)

**Rôle** : CLI headless, même cœur que l'app. `vk --help`. Commandes : `init`, `status`, `add`, `text` (hooks), `capture`, `context`, `guard`, `run`, `daemon`, `queue`, `review list|show|approve|reject|inbox`, `retry`, `cancel`, `undo`, `purge`, `pause|resume`, `thermal`, `backup`, `sync`, `secrets set|delete|has`, `test-provider`, `lint`, `garden`, `audit`, `route-test`, `import-kb-config`, `profile show|export|import|validate`, `doctor`, `search <mots…> [--vault ID] [--limit N]`, `reindex [--vault ID]` (code dans `src/search.rs`). `--json` partout.

`VK_HOME` (dossier unique), `VK_SECRETS=memory`, `VK_PRESETS`. Appelé avec `VK_CHILD=1` (depuis un agent lancé par l'app), `vk add/text/capture` ne fait rien (anti-boucle).

**Hooks d'agents** : `vk guard` (PreToolUse, n'ouvre ni profil ni base ; parité avec `hooks/guard.py` dans `guard_tests.rs`), `vk capture --hook --event <Event>`, `vk context` (SessionStart), `vk backup [--vault] [--no-push]`.

**Tests** : `cargo test -p vk-cli` — scénario complet + test **zéro réseau** (proxy espion).

`vk sync <watcher> [--run]` : scan one-shot d'un dossier suivi (met en file les fichiers éligibles ; `--run` les traite). Test : `tests/sync.rs`.

`vk retry <job>` ou `vk retry --failed` (échecs + jobs ignorés faute d'OCR/transcription ; affiche « N jobs relancés », `--json` : `{"relances": N}`) ; l'un des deux est obligatoire.

Après `vk run`, la CLI affiche les fournisseurs en pause et la commande
`vk resume provider:<id>`. Le compteur inclut les réessais.
