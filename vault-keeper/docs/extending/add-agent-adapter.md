# Brancher un autre agent CLI

1. `crates/vk-agents/src/adapters.rs` : un `impl AgentAdapter` (`invocation` = arguments + stdin, `parse` = JSON + usage si disponible, `env_passthrough` = variables d'auth strictement nécessaires).
2. `by_name()` : l'enregistrer.
3. Test avec un faux binaire shell (`crates/vk-agents/src/tests.rs`, `fake_agent`).

Profil :
```toml
[[providers]]
id = "mon-agent"
kind = "agent"
command = "mon-agent"
adapter = "mon-agent"
```

**Checklist sécurité**
- [ ] Outils / écriture / exécution de l'agent **désactivés** par ses options (lecture seule au minimum).
- [ ] Jamais le chemin du coffre dans les arguments ni le prompt.
- [ ] Aucune variable d'environnement en plus du strict nécessaire.
- [ ] Usage marqué `measured: false` s'il est estimé.

## Exemple : `qwen-code` (fork de Gemini CLI)

`QwenCode` dans `adapters.rs` reprend l'adaptateur Gemini (prompt sur stdin, sortie `--output-format json`, lecture de `response` + `stats`) et ajoute `--approval-mode plan` pour rester sans outils. `by_name` accepte `qwen` et `qwen-code` ; variables d'environnement transmises : `DASHSCOPE_API_KEY`, `OPENAI_API_KEY`, `OPENAI_BASE_URL`, `OPENAI_MODEL`. `detect_agents()` cherche aussi `qwen`.

> ⚠ Les drapeaux exacts (`--output-format`, `--approval-mode plan`, `--model`) sont déduits de Gemini CLI : **à vérifier contre un vrai binaire `qwen`** (`qwen --help`) avant de s'y fier. Le test utilise un faux binaire qui exige ces drapeaux.

Preset : `presets/providers/qwen-code-cli.toml`.

## Quel fournisseur pour quelle tâche ?

Qwen Code est un agent de **code** : lourd, lent à démarrer, pensé pour éditer des dépôts. Pour **classer** ou **résumer**, un modèle d'instruction local (`qwen3` / `qwen2.5` via Ollama) est meilleur et gratuit : voir le preset `presets/providers/ollama-qwen3.toml` (`qwen3:4b` rapide, `qwen3:14b` plus fin).
