# Audit UI (Playwright headless)

Parcours automatique de l'UI sur le backend de démo (`src/ipc/demo/`), sans fenêtre visible.

## Installation

```bash
cd vault-keeper/app/ui/audit
npm i                      # installe playwright (dépendance isolée de l'app)
npx playwright install chromium   # une seule fois, si le navigateur manque
```

## Lancement

1. Serveur avec le backend de démo (depuis `vault-keeper/app/ui`) :
   ```bash
   VITE_VK_MOCK=1 npx vite --port 1430 --strictPort
   ```
2. Audit (depuis `audit/`) :
   ```bash
   node run-audit.mjs
   ```

## Variables d'environnement

| Variable | Défaut | Rôle |
|---|---|---|
| `BASE_URL` | `http://127.0.0.1:1430` | URL du serveur |
| `PARTS` | `1,2,3,4,5` | Parties à exécuter : 1-3 parcours/clics/clavier, 4 scénarios limites + onboarding, 5 mesures, 6 Accueil en `avalanche` (à demander explicitement) |
| `SCREENS` | tous | Écrans, ex. `home,queue` |
| `SCENARIOS` | `empty,long,many,errors,avalanche` | Scénarios limites de la partie 4 ; s'il est défini, l'onboarding n'est pas relancé |
| `CONCURRENCY` | `3` | Sessions parallèles |
| `MAX_CLICKS` / `MAX_SHOTS_CLICK` | `70` / `10` | Plafonds du parcours de clics |
| `FRESH` | - | `1` : repart d'un `parcours.json` vide (sinon fusion avec l'existant) |
| `CWEBP`, `WEBP_Q` | `/opt/homebrew/bin/cwebp`, `82` | Encodeur et qualité WebP |

Exemple, n'ajouter que le scénario avalanche : `PARTS=4 SCENARIOS=avalanche node run-audit.mjs` puis `PARTS=6 node run-audit.mjs`.

## Sorties

`vault-keeper/docs/audits/ui-2026-11/` :
- `screens/` : captures `.webp`
- `data/parcours.json` : résultats bruts (fusionnés d'un lancement à l'autre)
- `data/parcours-resume.md` : résumé régénéré à chaque lancement

## WebP

Chaque capture est faite en PNG dans un fichier temporaire (`os.tmpdir()`), converti par `cwebp -quiet -q 82`, puis supprimé : aucun PNG n'est écrit dans `screens/`. `cwebp` : `brew install webp`.
