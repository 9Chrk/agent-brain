<!-- brain:option Navigation web headless uniquement (agent-browser / Playwright, pas de clics à l'écran) -->

## Interaction Web & Navigateur (Mode Headless Natif Uniquement)
- **Interdiction du Computer Use visuel** : n'utilise jamais de clics par coordonnées écran (X/Y) ni de captures d'écran en boucle pour naviguer.
- **Priorité aux outils natifs headless** : utilise exclusivement `agent-browser` (ou `playwright-cli`) en mode **headless** via l'arbre d'accessibilité (`snapshot` / refs `@e...`) pour ne jamais prendre le contrôle du navigateur actif ni voler le focus.
- **Court-circuit API** : privilégie l'appel direct aux endpoints API (via `curl` ou script Node.js) plutôt que la simulation d'interface graphique.
- **Mode visible uniquement sur demande** : n'ouvre une fenêtre visible (`--headed`) que sur demande explicite.
