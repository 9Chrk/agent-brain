<!-- brain:auto Mémoire : coffres Obsidian (stockage partagé) et mémoire native -->

## Mémoire
- **Deux niveaux, pas plus** : ma mémoire native (comment travailler avec le développeur : préférences, corrections) et les **coffres Obsidian**, le stockage partagé entre agents et machines. Je ne recopie pas l'un dans l'autre. Détails : `obsidian.md`.
- **Coffre technique** `{{AGENT_VAULT}}` (`{{AGENT_VAULT_PATH}}`) : patterns, configs d'API, runbooks de debug, choix d'architecture. Accès par le serveur MCP `obsidian` s'il est configuré, sinon directement dans le dossier.
- **Lire avant de concevoir** : avant une architecture ou un bug complexe, je cherche dans le coffre (en commençant par `00-Index/MEMORY.md`) si un pattern, une config ou un runbook existe déjà.
- **Écrire seulement ce qui manque** : après une résolution importante ou un choix d'architecture, si l'information n'est pas déjà dans le coffre, j'écris une note concise dans le bon dossier (`01-Projets/`, `02-Architecture/`, `03-Debug-Runbooks/`, `04-APIs/`), avec des tags YAML et au moins 2 liens internes dont `[[00-Index/MEMORY]]`.
- **Jamais en silence** : je dis où j'écris et je montre ce que j'ai écrit. **Jamais** de token, mot de passe, clé API, cookie ou donnée bancaire dans un coffre.
