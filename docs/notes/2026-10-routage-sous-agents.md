# Routage des sous-agents : mesures d'octobre 2026

> Note datée, **pas une règle**. Ces mesures viennent de la configuration de l'auteur en octobre 2026 : proxy multi-fournisseurs, harnais Claude Code et Codex personnalisés. Elles ne valent ni comportement universel ni banc d'essai contrôlé. À revérifier avant de s'y fier ; la règle elle-même est `rules/subagent-model-routing.md`.

## Prix catalogue (par million de jetons, entrée / sortie)

| Modèle | Prix |
|---|---|
| `gpt-6.1-sol`, `claude-sonnet-5-5` | 2 $ / 10 $ |
| `claude-opus-5-5` | 4 $ / 20 $ |
| `gpt-6-astra` | 10 $ / 50 $ |

Conséquence de l'époque : Astra devait rapporter cinq fois le prix de Sol pour se justifier.

## Codex multi-agent v2 derrière un proxy multi-fournisseurs

- Tests des 2026-10-19 et 2026-10-20 : **6 lancements natifs v2 sur 10 ont échoué**, dont 4 sur 8 avec un enfant GPT.
  - Parent servi par OpenAI : la tâche arrive chiffrée (`gAAAA…`), illisible pour un enfant servi par Claude.
  - Parent servi par Claude : la tâche arrive en clair, rejetée par un enfant OpenAI (`thinking_signature_invalid`).
- Codex sur `claude-opus-5-5` (v1, `fork_context`) : **5 lancements sur 5 réussis** (les quatre rôles et `claude-haiku-5-5`).

## Durées des workers CLI

- Worker Claude (`claude -p`), tâche courte : environ 30 s.
- Worker Codex, tâche triviale : médiane d'environ 24 s avec le profil `-p worker` (plugins, MCP et hooks coupés), environ 49 s sans, avec une charge système proche de 50.

## Anomalie d'alias

- En mode plan, `claude -p --model haiku` a exécuté `gpt-6.1-sol` au lieu du modèle du slot Haiku : l'alias suit `ANTHROPIC_DEFAULT_HAIKU_MODEL`, que le proxy réécrivait. D'où la consigne de la règle : toujours un identifiant de modèle complet.
