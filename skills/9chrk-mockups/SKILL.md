---
name: 9chrk-mockups
description: À utiliser quand la DA d'un projet est validée et qu'aucune maquette validée n'existe encore, avant de coder un écran ou un composant de front-end, quand on parle de maquette, wireframe, prototype d'écran, parcours utilisateur, placement des boutons, ou quand il faut mettre à jour les captures d'écran du projet (docs/screenshots/) après un changement visuel.
---

# 9chrk-mockups

Aucune ligne de front avant des **maquettes complètes et validées** (décision G4) : DA appliquée, placement
des boutons, parcours entiers, états. Puis, tout au long du projet, des **captures automatiques** dans
`docs/screenshots/` (décision G11).

```sh
MOCKUPS="${AGENTS_HOME:-$HOME/.agents}/skills/9chrk-mockups/scripts"
```

## Pré-requis
`docs/design/DA.md` en `status: validée` et `docs/design/tokens.json` présents. Sinon : `9chrk-art-direction`
d'abord.

## Procédure

1. **Cartographier les parcours** à partir de la spec, en **diagramme Mermaid** (`flowchart` écran →
   écran avec les actions sur les flèches ; `stateDiagram-v2` pour les états d'un écran : défaut, vide,
   chargement, erreur, **après action**), dans `docs/design/maquettes/README.md` (skill `9chrk-diagrams`).
   Le faire valider ; chaque nœud deviendra une maquette.
2. **Générer les variables CSS** : `node "$MOCKUPS/tokens-css.mjs"` → `docs/design/maquettes/tokens.css`.
3. **Écrire une maquette HTML statique par écran** dans `docs/design/maquettes/<ecran>.html`, à partir de
   `assets/maquette-modele.html` :
   - uniquement des `var(--…)` issues des tokens (aucune couleur, taille ou durée en dur) ;
   - vrais libellés en français, données plausibles, jamais de lorem ipsum ;
   - l'action principale est évidente ; la page se comprend sans explication ;
   - les états importants sont montrés (variantes `<ecran>--vide.html`, `--erreur.html`…) ;
   - aucun JavaScript métier : c'est une maquette, pas le produit.
   Alternative : outil de design (Figma, Claude Design) si l'utilisateur le préfère ; les exports vont dans
   `docs/design/maquettes/` et les captures restent obligatoires.
4. **Capturer** : `node "$MOCKUPS/capture.mjs"` → `docs/screenshots/<ecran>--<breakpoint>--<thème>.png`
   (mobile 390, tablette 834, bureau 1440 ; thèmes lus dans le front matter `themes:` de `DA.md`).
   **Regarder** les captures (toutes les tailles) avant de les montrer : débordements, alignements, contrastes.
5. **Présenter** les captures à l'utilisateur, parcours par parcours, et noter ses retours dans
   `docs/design/maquettes/README.md` (modèle : `assets/README-maquettes.md`). Itérer.
6. **Validation** : sur accord explicite seulement, `status: validée` dans ce README, commit. Le front peut
   commencer (phase 5 de `9chrk-phase-gate`).
7. **Ensuite, en continu** : après chaque changement visuel du vrai produit, relancer les captures de
   l'application réelle (voir `references/captures.md`) et commiter les PNG avec le changement.

## Règles
- Headless uniquement (jamais de fenêtre visible, jamais de clic par coordonnées).
- Une maquette validée fait foi : si l'implémentation doit s'en écarter, le dire et mettre la maquette à
  jour d'abord.
- Les données affichées dans les captures sont des données de démonstration.

## Critères de sortie
- [ ] Carte des parcours en Mermaid (valide, `mermaid-check.mjs`) ; chaque nœud a sa maquette.
- [ ] Chaque parcours de la spec a ses écrans et leurs états, en HTML utilisant les tokens.
- [ ] Captures générées pour tous les breakpoints et thèmes, relues.
- [ ] `docs/design/maquettes/README.md` en `status: validée` par l'utilisateur.

## Exemples
✅ Parcours « annuler une réservation » : liste → confirmation → **liste rechargée sans la réservation**
(l'état après action est maquetté).
❌ Coder directement le composant React « pour gagner du temps » puis montrer le résultat.
❌ Une maquette avec `color: #3b82f6` en dur.
❌ Montrer des captures sans les avoir regardées (texte coupé en mobile).
