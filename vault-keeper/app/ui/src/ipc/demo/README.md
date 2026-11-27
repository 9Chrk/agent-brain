# Backend de démo (dev uniquement)

Backend simulé riche pour auditer l'UI dans un navigateur, sans Tauri. Il implémente toute
l'interface `Backend` sur un état en mémoire : les mutations (approuver, rejeter, réessayer,
pause, purge, coffres…) modifient l'état et émettent les événements correspondants.

## Usage

```bash
npm run dev:mock          # = VITE_VK_MOCK=1 vite
```

Puis ouvrir `http://127.0.0.1:1420/?scenario=many` (ou un autre scénario). Sans `VITE_VK_MOCK=1`,
le comportement reste celui de `mock.ts` ; le backend de démo n'est jamais embarqué dans le build de
production (import dynamique derrière une constante figée par Vite). Dans Tauri, il est ignoré.

## Scénarios (`?scenario=`)

| Scénario | Contenu |
|---|---|
| `normal` (défaut) | 3 coffres (`etude`, `perso`, `travail`), ~300 notes, ~1350 tâches dans tous les états (900 en file ≈ 15 M de tokens, 90 en cours, 24 en revue, 200 en échec…), historique, usage, audit réseau |
| `empty` | 3 coffres vides, aucune tâche, aucun historique. `&vaults=0` : aucun coffre (onboarding) |
| `long` | Noms de fichiers de 120 caractères, chemins profonds, erreurs de 2000 caractères, titres de notes longs |
| `many` | 3000 notes, 1500 tâches, 500 entrées d'historique |
| `avalanche` | Base `normal` (≈ 900 en file, 90 en cours, 210 en échec) avec une rafale de 17 échecs récents en tête de `listJobs` (Cours1…15.pdf, TP8.pdf, Séance_4_tp_3.pdf, messages Leptonica / « PDF illisible » complets), moteur en pause globale, un nouvel échec émis toutes les ~2 s (journal « Échec : … ») même en pause. Reproduit le fil Activité saturé d'échecs de l'Accueil |
| `errors` | Méthodes qui rejettent, fournisseurs injoignables, coffre `travail` introuvable, thermique critique |

Les données sont déterministes (PRNG à graine fixe) ; seuls les horodatages dépendent de l'heure.

## Fichiers

- `index.ts` : le `Backend` (mutations, événements périodiques, recherche, lint, thermique, échecs).
- `data.ts` : génération de l'état (profil, notes, tâches, plans, historique, usage, audit).
- `text.ts` : corpus français (cours ULB, erreurs réalistes, markdown de revue).
- `scenarios.ts` : définition des scénarios et lecture de l'URL.
- `rng.ts`, `toml.ts` : utilitaires.

Limite connue : le graphe du Cortex de l'Accueil vient de `mock-cortex.ts` (choisi par l'UI hors Tauri),
il ne suit donc pas le scénario.
