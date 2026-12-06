<!-- brain:auto Capture automatique des sessions via Synapse (sy) -->
- **Synapse remplit les coffres tout seul** : les hooks `sy-*` (`{{AGENTS_HOME}}/hooks/sy-capture.sh` sur `Stop`, `PreCompact`, `SessionEnd`) capturent chaque session. L'essentiel y est donc déjà : je n'écris à la main que ce que la capture a manqué, et je ne demande pas « faut-il l'ajouter au coffre ? ».
- Pour chercher : `sy search "<mots-clés>"` ou le MCP, c'est le même contenu. Je n'écris jamais dans les fichiers générés par Synapse (`00-Index/AUTO-INDEX.md`, `00-Index/QUALITE.md`, MOC générés).
- Source de vérité : Synapse (`sy status`, `sy doctor`), dépôt [synapse](https://github.com/9Chrk/synapse). Le pipeline Python `kb` n'existe plus.
