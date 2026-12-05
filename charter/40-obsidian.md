<!-- brain:auto Mémoire technique dans un coffre Obsidian -->

## Mémoire Inter-Projets & Maillage du Graphe Obsidian (coffre `{{AGENT_VAULT}}`)
- Le coffre de mémoire technique est `{{AGENT_VAULT_PATH}}`. Passe par le serveur MCP `obsidian` s'il est configuré, sinon lis et écris directement dans ce dossier.
- **Avant de concevoir une architecture ou résoudre un bug complexe** : consulte le coffre (en commençant par `00-Index/MEMORY.md`) pour vérifier si un pattern, une config API ou un runbook existe déjà.
- **À la fin d'une résolution importante ou d'un choix d'architecture** : crée ou mets à jour une note Markdown concise dans le dossier thématique (`01-Projets/`, `02-Architecture/`, `03-Debug-Runbooks/`, `04-APIs/`), ajoute des tags YAML (`tags: [projet, debug, api, architecture]`) et insère au moins 2 liens internes `[[dossier/nom-note]]` (dont `[[00-Index/MEMORY]]`) pour alimenter le graphe Obsidian sans notes orphelines.
