# Captures : détails et cas particuliers

## Application réelle (après le front)
1. Démarrer le serveur de dev en arrière-plan sur des **données de démonstration** (jamais le compte réel
   de l'utilisateur) et attendre qu'il réponde.
2. Décrire les pages dans `docs/screenshots/captures.json` :
   ```json
   { "baseUrl": "http://localhost:5173",
     "pages": [{ "name": "accueil", "path": "/" }, { "name": "reservations", "path": "/reservations" }],
     "breakpoints": { "mobile": 390, "tablette": 834, "bureau": 1440 },
     "themes": ["clair"] }
   ```
3. `node "$MOCKUPS/capture.mjs" --config docs/screenshots/captures.json`
4. **Arrêter le serveur** lancé.

Pages derrière une connexion : prévoir une route de démo ou un utilisateur de test local ; ne jamais
taper de vrais identifiants.

## Thèmes
Le script force `prefers-color-scheme` **et** `data-theme="light|dark"` sur `<html>`. Si l'app gère son thème
autrement (classe `dark`, stockage local), l'adapter dans l'app pour qu'elle lise `prefers-color-scheme`
par défaut : c'est aussi ce que l'utilisateur final attend.

## Sans Playwright : agent-browser (headless)
```sh
agent-browser open "file://$PWD/docs/design/maquettes/accueil.html"
agent-browser set viewport 390 900
agent-browser screenshot docs/screenshots/accueil--mobile--clair.png --full
agent-browser close
```
Répéter par breakpoint ; garder le même nommage `<page>--<breakpoint>--<thème>.png`.

## Nommage et usage
- `docs/screenshots/<page>--<breakpoint>--<thème>.png`, résolution ×2, animations réduites.
- `docs/screenshots/index.md` est régénéré à chaque passage (galerie).
- Le README pioche ses captures ici (skill `9chrk-readme-writer`) ; on ne retouche pas les PNG à la main.
