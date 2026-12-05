# README : une seule DA pour tous mes dépôts

Références à imiter : `9Chrk/Arkanoid`, `9Chrk/ULB-StudyShare` et le README d'agent-brain. Gabarit : `templates/README.md.template` · skill : `9chrk-readme-writer`. Toujours en **français**.

## 1. En-tête (dans cet ordre)

1. `# Nom du projet` seul.
2. Une ligne de **badges shields.io `flat-square`** (3 à 5) : langage / version, outil ou framework principal, base de données, licence.
3. **Pitch** d'un paragraphe : « X est **un … en …** », mot clé en gras, ce que ça fait (et ne fait pas).
4. Un second paragraphe : fonctionnalités marquantes ou comment le dépôt s'intègre.
5. **Blockquote de contexte** : `> Projet académique ULB — INFO-F202` ou `> Dépôt personnel · …`, avec lien vers le dépôt voisin le cas échéant.
6. Le **visuel** (§2), puis `---`, puis le sommaire.

**Badges** : couleurs nommées des dépôts de référence — `blue` pour le langage, `orange` pour l'outil / la base, `green` pour l'UI ou la licence. Variante sobre en hexadécimal (`374151`, `4F46E5`, `059669`) pour les dépôts d'outillage comme agent-brain.

## 2. Visuel quasi obligatoire

- 99 % du temps : bannière / image d'en-tête **et** captures ou GIF. Si le projet est visuel, on le **montre**, on ne se contente pas de l'expliquer.
- Section `## 📸 Captures d’écran` juste après l'en-tête : une grande capture, puis des **tableaux** de captures légendées (3 colonnes), tirées de `docs/screenshots/`.
- Sans interface : bannière + démo terminal (GIF, ou bloc `text` d'une vraie sortie).

## 3. Sections

Titres H2 préfixés d'un emoji, chacun précédé d'une ancre sans accents `<a id="…"></a>` reprise dans le sommaire.

**Obligatoires** (quel que soit le projet) :

| Section | Contenu |
|---|---|
| `📸 Captures d’écran` | voir §2 |
| `📖 Sommaire` | liens vers chaque ancre |
| `✨ Fonctionnalités` | liste courte, mot clé en gras |
| `🧰 Prérequis` | versions exactes |
| `📦 Installation` | commandes copiables |
| `▶️ Lancement` / `🎮 Utilisation` | comment s'en servir |
| `🧱 Architecture` | diagramme Mermaid (`diagrammes.md`) + modules, couches MVC, rôle des fichiers clés |
| `📂 Structure du projet` | arborescence `text` commentée, commentaires alignés (ne remplace pas le diagramme) |
| `🧪 Tests` / `Vérifications` | commandes locales exactes (`check`) |
| `❗ Problèmes fréquents` | H3 = symptôme (souvent le message d'erreur en `code`), paragraphe = cause + correctif |
| `🤝 Contribuer` | lien vers `CONTRIBUTING.md` et `CHANGELOG.md` |
| `📜 Licence` | une phrase + lien vers `LICENSE` |

**Optionnelles** (seulement si le projet en a besoin) : `⚙️ Configuration`, `🗃️ Données et persistance`, `🧬 Flux général` (`sequenceDiagram` ou `flowchart` Mermaid), `🔌 API` (seulement s'il y a une API), `🎨 Direction artistique` (projets avec front : palette au format figé de `art-direction.md` §11, lien vers `docs/design/DA.md`), `🗺️ Feuille de route`, `📄 Documentation`, `🔗 Dépôts liés`.

❌ Section « API » vide pour une app sans API · ❌ section « Captures » sans capture.

## 4. Style

- Typographie française : apostrophe `’`, guillemets « », tiret cadratin `—`, point médian `·`.
- **Tableaux** pour toute liste à deux colonnes ou plus.
- Architecture et flux en **Mermaid**, jamais en ASCII (`diagrammes.md`).
- Phrases courtes, concrètes, au présent ; on nomme les vrais fichiers et les vraies commandes.

## 5. Fichiers toujours présents

- **Licence** : MIT par défaut (`templates/LICENSE.MIT`) ; une autre si elle est plus adaptée, en le justifiant.
- **`CHANGELOG.md`** (`templates/CHANGELOG.md.template`), mis à jour à chaque changement visible.
- **`CONTRIBUTING.md`** (`templates/CONTRIBUTING.md.template`).

Le README est mis à jour dans la même PR que le changement qu'il décrit (commandes, structure, captures).
