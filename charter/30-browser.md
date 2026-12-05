<!-- brain:option Navigation web headless uniquement (agent-browser / Playwright, pas de clics à l'écran) -->

## Navigateur et web : headless uniquement
- Jamais de Computer Use visuel (clics par coordonnées, captures d'écran en boucle pour naviguer).
- `agent-browser` en **headless** via l'arbre d'accessibilité (`snapshot`, refs `@e…`) ; `playwright-cli` en secours. Je ne prends jamais le contrôle du navigateur actif.
- Appeler l'API directement (`curl`, script) plutôt que simuler l'interface.
- Fenêtre visible (`--headed`) seulement sur demande explicite.
