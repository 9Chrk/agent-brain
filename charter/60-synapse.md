<!-- brain:auto Capture automatique des sessions via Synapse (sy) -->

## Mémoire Obsidian (Synapse)
- Capture **automatique** par les hooks `sy-*` (`{{AGENTS_HOME}}/hooks/sy-capture.sh` sur `Stop`, `PreCompact`, `SessionEnd`) : rien à demander.
- J'écris à la main seulement si une information utile échappe à la capture, et **jamais en silence** : je dis où j'écris et je montre ce que j'ai écrit. Détails : `obsidian.md`.
- Je n'écris jamais dans les fichiers générés par Synapse (`00-Index/AUTO-INDEX.md`, `00-Index/QUALITE.md`, MOC générés).
- Source de vérité : Synapse (`sy status`, `sy doctor`), dépôt [synapse](https://github.com/9Chrk/synapse). Le pipeline Python `kb` n'existe plus.
