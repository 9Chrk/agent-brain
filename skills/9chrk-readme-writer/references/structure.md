# Structure et DA des README (références : le README d'agent-brain et un dépôt de référence du profil)

Gabarit canonique : `${AGENTS_HOME:-$HOME/.agents}/templates/README.md.template` (+ `templates/readme/`
pour les variantes). Règles détaillées : `rules/readme.md`. Ce fichier résume ce que la skill applique.

## En-tête (dans cet ordre)
1. `# nom-du-depot` seul.
2. Une ligne de badges shields.io `style=flat-square`, couleurs `374151` (gris), `4F46E5` (indigo),
   `059669` (vert) : langage/stack, licence, et un compteur utile si pertinent.
3. **Bannière** : `docs/banner.png` (ou `.svg`), 1280×640 environ, sobre, dans la DA du projet.
   Pas de bannière disponible → la créer avec la skill `design` ou demander à l'utilisateur ; ne pas
   l'omettre en silence.
4. Pitch d'un paragraphe, mot clé en **gras**, « ce dépôt est / ne contient pas ».
5. Paragraphe « comment il s'intègre » si utile.
6. Blockquote de contexte : `> Dépôt personnel · …` avec lien vers le dépôt voisin.
7. Capture principale ou GIF (projet visuel : on **montre**).
8. `---`

## Sections
Titres H2 préfixés d'un emoji, chacun précédé d'une ancre ASCII `<a id="…"></a>` (sans accents).

| Obligatoire | Optionnelle (seulement si pertinent) |
|---|---|
| 📖 Sommaire | 🧬 Architecture — **obligatoire dès qu'il y a du code** : `flowchart` Mermaid des modules (jamais d'ASCII) |
| ✨ Fonctionnalités (ou ✨ Contenu) | 🎨 Direction artistique (**si `docs/design/DA.md`**) |
| 🧰 Prérequis | 🔌 API (**si contrat d'API**) |
| 📦 Installation | 🗺️ Feuille de route (si `docs/plan/phases.md`) |
| 🚀 Utilisation | 🖼️ Captures (galerie de `docs/screenshots/`) |
| 📂 Structure du dépôt | ❗ Problèmes fréquents (H3 = symptôme, paragraphe = cause + correctif) |
| 🧪 Vérifications (commandes locales exactes) | 🔗 Dépôts liés |
| 📄 Licence (+ liens CHANGELOG, CONTRIBUTING) | 🪝 Hooks, 🧠 Skills… (dépôts de config) |

## Palette (section Direction artistique)
Générée **une seule fois** depuis les tokens validés, puis figée :
```sh
python3 "$README_PY" palette --tokens docs/design/tokens.json
```
Le bloc entre `<!-- palette:start … -->` et `<!-- palette:end -->` ne se modifie qu'à la demande de
l'utilisateur ; `readme.py check` signale toute modification par rapport au dernier commit.

## Captures
```markdown
<p align="center">
  <img src="docs/screenshots/accueil--bureau--clair.png" alt="Écran d'accueil : liste des réservations du jour" width="860">
</p>
```
Texte alternatif qui décrit ce qu'on voit. Pour un projet avec mobile : une capture bureau + une mobile côte
à côte. GIF court (< 8 s, < 5 Mo) pour une interaction clé.

## Typographie française
Apostrophe `’`, guillemets « », tiret cadratin `—`, point médian `·`, espace avant `:` `;` `?` `!`.
Tableaux pour toute liste à deux colonnes. Arborescence commentée, commentaires alignés en colonne.

## Documents liés (décision E6)
- `LICENSE` : MIT par défaut (autre licence justifiée dans une ADR).
- `CHANGELOG.md` : Keep a Changelog en français ; chaque PR notable ajoute une ligne sous « Non publié ».
- `CONTRIBUTING.md` : branches, commits, vérification locale, conventions de code.

## Diagrammes (décision K)
Architecture, flux, parcours, états, données : diagrammes Mermaid (skill `9chrk-diagrams`), jamais de
schéma ASCII. Seule l'arborescence de `📂 Structure du dépôt` reste un arbre texte. `readme.py check`
exige la section 🧬 avec un bloc ```` ```mermaid ```` dès que le dépôt contient du code, et refuse les
schémas ASCII.
