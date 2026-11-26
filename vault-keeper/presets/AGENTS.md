# presets/

Tout ce qu'on adapte **sans coder** (les fichiers de `<config>/presets/` ont priorité) :

| Fichier | Rôle |
|---|---|
| `questionnaire.yaml` | QCM d'onboarding (`docs/extending/add-question.md`) |
| `profiles/*.toml` | fragments de profil fusionnés par le QCM : structures (para, zettel, johnny) et **presets d'usage** (ci-dessous) |
| `providers/*.toml` | fournisseurs prêts à l'emploi (ollama, anthropic, openai, mistral, openrouter, claude/codex/gemini CLI) |
| `pipelines/*.toml` | suites d'étapes + prompt + limites (`add-stage.md`) |
| `prompts/*.md` | prompts système (`{{folders}}`, `{{inbox}}`, `{{language}}`, `{{catalog}}`) |
| `pricing.toml` | prix/token **locaux**, jamais téléchargés |

Les identifiants de modèles ne sont jamais codés en dur : `A-RENSEIGNER` dans les presets API.
`cargo test -p vk-onboarding` valide le questionnaire et chaque preset.

## Presets d'usage (règles préfaites)

Un fragment de `profiles/` qui porte une table `[preset]` (`name`, `summary`, `audience`, `order`) est un
**preset d'usage** : étudiant, dev, chercheur, perso, pro, veille, journal, recettes. Il est proposé par la question
`usage` du QCM **et** listé / ajouté plus tard depuis l'écran Aiguillage (« Règles préfaites »).
* Contenu autorisé : `[preset]`, `[[vaults]]` (dossiers : `color`, `desc`, `default_type`, `sensitivity`) et `[[routing.rules]]`. Rien d'autre (testé).
* **Pas de `[[llm.routes]]`** : une route exige un fournisseur déclaré (`vk-config` refuse sinon). Les actions du lot D passent par
  `write_action` d'une règle (`split`, `tag_link`, `journal`, `tasks`), qui n'a besoin d'aucun fournisseur. Pas d'identifiant de modèle.
* Sensibilité : `sensitivity = "secret"` sur le dossier ⇒ local uniquement (perso, journal). Le dossier du journal doit s'appeler `Journal`, celui des tâches `Tâches`.
* Les motifs de règle sont **uniques** entre presets (le moteur retrouve la règle par son motif).
* Ajout depuis l'UI : dossiers déjà présents laissés intacts, règles déjà présentes ignorées, nouvelles règles **après** celles de l'utilisateur ; idempotent.
Recette : `docs/extending/add-preset.md`.
