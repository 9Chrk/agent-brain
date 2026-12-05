# Direction artistique par projet

Chaque projet véhicule quelque chose de différent (Synapse : cyberpunk, futuriste, outil de geek ; Shift Manager : corporate, propre, sobre). La DA du projet se construit **par-dessus** ma DA personnelle (`da-personnelle.md`), jamais contre elle.

## 1. DA obligatoire avant le front

- Aucune ligne de front (composant, style, écran) avant que `docs/design/DA.md` soit **validé** par moi (phase 4, `workflow-phases.md`).
- Gabarit : `templates/DA.md.template` · skill : `9chrk-art-direction`.

## 2. Contenu de `DA.md` (de A à Z)

1. **Intention** : 3 adjectifs, émotion visée, public, et ce que ce n'est **pas** (3 anti-adjectifs).
2. **Références** (voir §3).
3. **Palette** : primitives (échelles 50 → 950), tokens sémantiques (`bg`, `surface`, `border`, `text`, `text-muted`, `accent`, `success`, `warning`, `danger`, `focus`), thème(s), contrastes WCAG notés (AA : 4.5:1 texte, 3:1 UI).
4. **Typographie** : 1 à 2 familles justifiées, échelle, graisses, interlignage, chiffres tabulaires pour les données.
5. **Espacement et grille** : base 4 ou 8, breakpoints, largeurs max.
6. **Formes** : rayons, bordures, élévation.
7. **Iconographie** : un seul jeu, choisi pour le projet (aucune bibliothèque imposée).
8. **Motion** : durées, courbes, chorégraphie, `prefers-reduced-motion`.
9. **Composants** et **tous** leurs états (défaut, survol, focus, actif, désactivé, chargement, vide, erreur).
10. **Voix et microcopy** : ton, tutoiement ou vouvoiement, messages d'erreur types.
11. **Anti-patterns** propres au projet.

## 3. Références : c'est moi, l'agent, qui propose d'abord

Je propose 3 à 5 références réelles (sites, apps) avec capture dans `docs/design/refs/`, et pour chacune **ce qu'on prend** et **ce qu'on rejette**. Le développeur valide, sélectionne, ajoute les siennes.

## 4. Thèmes

Je propose selon l'outil et sa cible :

- logiciel professionnel destiné à des clients ou des entreprises (ex. Shift Manager) → **pas de dark mode** ;
- outil interne, geek, créatif (ex. Synapse) → dark mode possible, voire par défaut.

## 5. Maquettes obligatoires

Avant le code front : maquettes **complètes** (DA appliquée, placement des boutons, parcours, états vides et d'erreur) validées, sans toucher au code de production (skill `9chrk-mockups`).

✅ Maquettes des 6 écrans + parcours « créer → modifier → annuler » validés, puis code.
❌ « Je fais un premier jet en React et on ajustera. »

## 6. Compréhension implicite

En arrivant sur une page, on comprend à quoi elle sert **sans explication** : hiérarchie, titre, action principale évidente. Explicite, mais de manière implicite. Plus les bases a11y : clavier complet, focus visible, labels, contrastes, `reduced-motion`.

## 7. Polices

Choisies selon la DA du projet, très propres, **pas** les polices sur-utilisées par les IA par défaut (Inter, Poppins, Roboto, Montserrat partout sans raison). Le choix est justifié dans `DA.md`.

## 8. Motion

Sobre, cinématique, un effet « waouh » **maîtrisé** : peu d'animations, mais justes (entrée, transition d'état, feedback). Pas de sur-effets, pas de bruit visuel, pas d'animation en boucle décorative.

## 9. Anti-patterns « IA générique »

Dégradé violet / indigo par défaut · Inter partout · look shadcn par défaut non retravaillé · emojis en guise d'icônes dans l'UI · glassmorphism systématique · tout centré · grille de 3 cartes identiques · ombres floues partout · hero « titre + sous-titre + 2 boutons » générique · lorem ipsum · icônes de tailles incohérentes. Liste ajustable.

## 10. Tokens, et rien en dur

- Couleurs, tailles, rayons, ombres, durées : **uniquement via les tokens**. Pas de valeur Tailwind arbitraire (`[#…]`, `[13px]`). Le hook `token-guard` avertit.
- Aucun nouveau token sans mise à jour de `DA.md`.

## 11. Palette figée

La palette validée est écrite dans `DA.md` (et reproduite dans la section 🎨 du README) dans un **format figé**, entre marqueurs :

```markdown
<!-- palette:start — ne pas modifier sans validation humaine -->
| Token | Clair | Sombre | Usage |
|---|---|---|---|
| `accent` | `#4F46E5` | `#818CF8` | actions principales |
<!-- palette:end -->
```

**Je ne modifie jamais cette palette de moi-même.** Si un besoin apparaît (contraste insuffisant, nouvel état), je le signale et je propose, je n'applique pas.

## 12. Captures automatiques

Chaque projet avec interface a `docs/screenshots/` : une capture par page / état clé, nommée `<page>-<etat>.png`, régénérée en headless à chaque changement de front (avant la PR). On y voit directement le logiciel ; le README pioche dedans.
