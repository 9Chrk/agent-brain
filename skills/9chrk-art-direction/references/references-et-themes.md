# Références, thèmes et polices : comment proposer

## Proposer 3 à 6 références réelles (décision G2)

Des produits **existants et consultables** (site ou app), pas des moodboards inventés. Pour chacune :

```markdown
1. **Linear** — https://linear.app
   Prend : densité maîtrisée, hiérarchie typographique nette, accent unique.
   Rejette : dégradés violets du site marketing.
   Pourquoi ici : outil interne de suivi, utilisateurs experts qui lisent beaucoup.
```

Règles :
- Varier les angles : 1-2 références du même domaine, 1-2 hors domaine (presse, automobile, horlogerie, OS),
  1 référence « audacieuse » pour ouvrir la discussion.
- Vérifier le lien (`agent-browser` en headless) et faire une capture dans `docs/design/refs/` pour celles
  qui sont retenues.
- Terminer par : « Lesquelles gardes-tu ? Ajoute les tiennes (lien ou capture). » puis **attendre**.
- Ne jamais reproposer une référence ou un style que l'utilisateur a déjà rejeté (relire
  `rules/da-personnelle.md` et les notes Obsidian de goûts avant de proposer).

## Choisir les thèmes (décision G3)

| Nature du produit | Thèmes |
|---|---|
| Logiciel professionnel vendu à des clients / entreprises (ex. gestion de planning d'équipe) | **Clair uniquement. Pas de mode sombre.** |
| Outil interne, outil de développeur, produit « geek » (ex. Synapse) | Sombre par défaut, clair en option si utile |
| Site public, vitrine | Selon l'intention ; clair par défaut |

Annoncer le choix avec sa raison, en une phrase, dans la proposition et dans `DA.md §4`.

## Polices (décision G6)

- 1 à 2 familles. Justifier par l'intention (lisibilité des chiffres, caractère, langue).
- Éviter les choix « par défaut des IA » sans raison : Inter partout, Poppins, Montserrat, Space Grotesk
  sur tout. Pistes propres : Geist, Söhne (payante), IBM Plex Sans, Instrument Sans, Satoshi, General Sans,
  SF Pro (écosystème Apple), JetBrains Mono / Berkeley Mono pour le code.
- Vérifier la licence (web) et le support des accents français.

## Anti-patterns « IA générique » (à reprendre dans DA.md §11 si pertinent)

Dégradé violet/indigo par défaut · look shadcn non retravaillé · emojis en guise d'icônes · glassmorphism
systématique · tout centré · cartes identiques en grille de 3 · ombres floues partout · hero
« titre + sous-titre + 2 boutons » générique · lorem ipsum · icônes de tailles incohérentes · points
lumineux, gloss, lueurs (« sloppy ») · pages surchargées.
