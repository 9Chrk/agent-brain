<!-- brain:auto Capture automatique des sessions via Synapse (sy) -->

## Pipeline automatique Obsidian (Synapse `sy`)
- La capture est **automatique** : les hooks Stop / PreCompact / SessionEnd (`{{AGENTS_HOME}}/hooks/sy-capture.sh`) envoient la session à Synapse, qui extrait les faits durables et les récaps vers les coffres. Pas besoin de demander à l'utilisateur s'il faut « ajouter au coffre ».
- Les règles de mémoire Obsidian ci-dessus restent valables pour les décisions importantes, mais n'écris jamais dans les fichiers générés par Synapse (`00-Index/AUTO-INDEX.md`, `00-Index/QUALITE.md`, MOC générés).
- **Source de vérité** : Synapse (`profile.toml`, `sy status`, `sy doctor`, écran Réglages de l'app), dépôt [synapse](https://github.com/9Chrk/synapse). L'ancien pipeline Python `kb` n'existe plus : ne le relance jamais.
