---
name: 9chrk-art-direction
description: À utiliser avant d'écrire la moindre ligne de front-end d'un projet, quand il n'existe pas de docs/design/DA.md validée, quand on parle de direction artistique, charte graphique, identité visuelle, palette, couleurs, typographie, thème clair/sombre, mode sombre, tokens de design, contraste ou « le style de l'app », ou quand l'utilisateur dit qu'il n'aime pas un choix visuel.
---

# 9chrk-art-direction

Produit la DA d'un projet de A à Z, **avant** les maquettes et le front (phase 4 des phases). Deux niveaux à
ne jamais confondre :

| Niveau | Fichier | Portée |
|---|---|---|
| DA personnelle | `${AGENTS_HOME:-$HOME/.agents}/rules/da-personnelle.md` | Tous les projets : goûts, rejets durables |
| DA du projet | `docs/design/DA.md` + `docs/design/tokens.json` | Ce projet seulement |

## Procédure

1. **Lire** `rules/da-personnelle.md` (s'il existe) et `rules/art-direction.md`. Rappel de la DA personnelle :
   minimaliste, esprit Apple, touche futuriste ; sobriété et beauté ; jamais d'effets « sloppy » (points
   lumineux, gloss partout) ni de pages surchargées.
2. **Cadrer l'intention** en un tour : à qui sert le produit, quelle émotion, 3 adjectifs proposés + 3
   anti-adjectifs, et les **parcours principaux en diagramme Mermaid** (`flowchart` des écrans, skill
   `9chrk-diagrams`) pour que la DA serve ces parcours. Tu proposes, l'utilisateur corrige.
3. **Proposer 3 à 6 références réelles** (format et règles : `references/references-et-themes.md`), puis
   **attendre** sa sélection et ses propres références. Ne pas avancer sur la palette avant.
4. **Thèmes** : appliquer la règle — logiciel pro pour clients/entreprises = **clair uniquement, pas de
   mode sombre** ; outil interne/geek = sombre OK. Annoncer le choix et sa raison.
5. **Palette et tokens** : primitives 50→950 (neutre + accent + éventuel secondaire), tokens sémantiques
   (`bg`, `surface`, `surface-raised`, `border`, `text`, `text-muted`, `accent`, `accent-fg`, `focus`,
   `success`, `warning`, `danger`) par thème, dans `docs/design/tokens.json` (format : `assets/tokens.json`).
6. **Vérifier les contrastes** — obligatoire, jamais « à l'œil » :
   ```sh
   python3 "${AGENTS_HOME:-$HOME/.agents}/skills/9chrk-art-direction/scripts/contrast.py" \
     --tokens docs/design/tokens.json --markdown
   ```
   Tout doit passer (4.5:1 texte, 3:1 composants). Corriger la palette, relancer, coller le tableau dans
   `DA.md §3`.
7. **Rédiger `docs/design/DA.md`** depuis `templates/DA.md.template` (sinon `assets/DA.md`) en
   `status: brouillon` : typo, espacements, formes, icônes, motion, états de composants, microcopy,
   interdits du projet, définition de « terminé ».
8. **Montrer** un rendu (page HTML statique avec les tokens : palette, typo, boutons dans tous leurs états,
   en clair/sombre si applicable) plutôt qu'une description. Itérer.
9. **Validation** : sur accord explicite de l'utilisateur seulement, passer `status: validée`, commit
   (« Valide la DA du projet : … »). Suite : `9chrk-mockups`.

## « Je n'aime pas » ≠ « on ne fait pas ça ici »

| L'utilisateur dit | Où l'écrire |
|---|---|
| « Je n'aime pas les dégradés violets » · « J'ai horreur des ombres floues » · « jamais de… » | `rules/da-personnelle.md` → vaut pour **tous** les projets |
| « Pas de mode sombre pour ce client » · « ici on reste très corporate » · « pour ce projet, pas de… » | `DA.md §11` → **ce projet** seulement |
| Ambigu (« pas de vert ») | **Demander** : « Pour tous tes projets, ou seulement celui-ci ? » |

Écrire dans `rules/da-personnelle.md` : le dire (« J'ajoute à ta DA personnelle : … »), montrer la ligne
ajoutée, commit dans agent-brain. Jamais en silence.

## Règles
- Aucune couleur, taille, rayon, ombre ou durée hors tokens ; un nouveau token = mise à jour de `DA.md`.
- Une seule couleur d'accent, utilisée avec parcimonie (≈ 10 %).
- Polices : pas de police sur-utilisée par les IA sans raison (voir référence) ; 1 à 2 familles.
- La page doit se comprendre sans explication (G5) : hiérarchie claire, un seul appel à l'action principal.

## Critères de sortie
- [ ] `DA.md` complète, `status: validée` donné par l'utilisateur.
- [ ] `tokens.json` lisible, `contrast.py --tokens` vert, tableau collé dans `DA.md`.
- [ ] Références retenues capturées dans `docs/design/refs/`.

## Exemples
✅ Logiciel de planning vendu à des PME → thème clair seul, annoncé : « pas de mode sombre : outil pro
destiné à tes clients ».
✅ « Je n'aime pas le glassmorphism » → ajouté à `da-personnelle.md`, annoncé, montré.
❌ Choisir la palette avant que l'utilisateur ait sélectionné ses références.
❌ Déclarer les contrastes « bons » sans lancer le script.
❌ Écrire `status: validée` parce que « ça semble terminé ».
