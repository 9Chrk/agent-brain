# presets/

Tout ce qu'on adapte **sans coder** (les fichiers de `<config>/presets/` ont priorité) :

| Fichier | Rôle |
|---|---|
| `questionnaire.yaml` | QCM d'onboarding (`docs/extending/add-question.md`) |
| `profiles/*.toml` | fragments de profil (structures de dossiers, règles) fusionnés par le QCM |
| `providers/*.toml` | fournisseurs prêts à l'emploi (ollama, anthropic, openai, mistral, openrouter, claude/codex/gemini CLI) |
| `pipelines/*.toml` | suites d'étapes + prompt + limites (`add-stage.md`) |
| `prompts/*.md` | prompts système (`{{folders}}`, `{{inbox}}`, `{{language}}`, `{{catalog}}`) |
| `pricing.toml` | prix/token **locaux**, jamais téléchargés |

Les identifiants de modèles ne sont jamais codés en dur : `A-RENSEIGNER` dans les presets API.
`cargo test -p vk-onboarding` valide le questionnaire et chaque preset.
