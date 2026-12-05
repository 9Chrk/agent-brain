---
name: 9chrk-readme-writer
description: À utiliser quand il faut écrire, réécrire ou mettre à jour le README d'un dépôt de l'utilisateur, quand une fonctionnalité, une commande, l'installation, l'arborescence ou les captures ont changé et que le README ne le reflète plus, avant une livraison ou une release, ou quand LICENSE, CHANGELOG.md ou CONTRIBUTING.md manquent ou sont à mettre à jour.
---

# 9chrk-readme-writer

Tous les dépôts de l'utilisateur partagent **la même DA de README** (décision E1) : en français, une bannière
et des captures (on montre, on n'explique pas seulement), des sections obligatoires toujours présentes, des
sections optionnelles seulement quand elles ont du contenu, une palette figée, et toujours LICENSE,
CHANGELOG, CONTRIBUTING.

```sh
README_PY="${AGENTS_HOME:-$HOME/.agents}/skills/9chrk-readme-writer/scripts/readme.py"
python3 "$README_PY" check        # audit : erreurs (bloquantes) et avertissements
python3 "$README_PY" palette      # bloc de palette figé, depuis docs/design/tokens.json
```

## Procédure

1. **Lire avant d'écrire** : `rules/readme.md` (s'il existe), `references/structure.md`, le README actuel,
   `AGENTS.md`, `docs/plan/phases.md`, `docs/design/DA.md`, la liste de `docs/screenshots/`. Lancer
   `check` pour connaître les écarts.
2. **Partir du gabarit** `templates/README.md.template` (variante adaptée dans `templates/readme/` : app
   desktop, app web, CLI, bibliothèque, dépôt de config) pour un nouveau README ; pour une mise à jour,
   **modifier seulement les sections concernées** et garder le reste mot pour mot.
3. **Écrire le fond** à partir du code réel : commandes copiées depuis `AGENTS.md` / `scripts/check.sh`
   (testées, jamais inventées), arborescence générée depuis le disque, fonctionnalités réellement livrées
   (pas la feuille de route).
4. **Diagrammes** : section 🧬 Architecture en `flowchart` Mermaid tiré des vrais modules (skill
   `9chrk-diagrams`) ; tout schéma ASCII existant est converti. L'arbre `📂 Structure du dépôt` reste texte.
5. **Visuels** : bannière en tête ; captures tirées de `docs/screenshots/` (régénérées avec
   `9chrk-mockups` si elles sont périmées) ; texte alternatif descriptif.
6. **Palette** (projets avec DA) : générer le bloc une seule fois avec `palette`, le coller dans la section
   🎨 ; ensuite ne **jamais** le retoucher sans demande explicite.
7. **Documents liés** : créer ou mettre à jour `LICENSE` (MIT par défaut), `CHANGELOG.md` (ligne sous
   « Non publié » pour chaque changement notable), `CONTRIBUTING.md`, et les lier depuis la section Licence.
8. **Vérifier** : `check` sans erreur ; relire le rendu (aperçu Markdown) ; liens et ancres cliquables.
9. Commit séparé (« Met à jour le README : section Installation et captures »).

## Règles
- Français, typographie soignée (’ « » — ·). Code, commandes et noms de fichiers en `code`.
- Aucune attribution à une IA, nulle part (le script la détecte). Le README parle au nom de l'utilisateur.
- Pas de section vide « à venir » : une section optionnelle sans contenu n'existe pas.
- Pas de promesse non tenue : une fonctionnalité non livrée va dans la feuille de route, pas dans ✨.
- Un README long n'est pas un but : chaque section courte et utile.

## Critères de sortie
- [ ] `readme.py check` : 0 erreur ; avertissements traités ou justifiés à l'utilisateur.
- [ ] Bannière + au moins une capture pour tout projet visuel.
- [ ] Architecture en diagramme Mermaid valide, aucun schéma ASCII.
- [ ] Commandes du README exécutées au moins une fois dans cette session.

## Exemples
✅ Nouvelle commande `sy doctor` → mise à jour de 🚀 Utilisation et ❗ Problèmes fréquents, ligne au
CHANGELOG, rien d'autre ne bouge.
❌ Réécrire tout le README pour ajouter une ligne d'installation.
❌ Corriger « une couleur qui semble fausse » dans le bloc palette.
❌ Un README d'app sans aucune capture parce que « c'est surtout du back-end » alors qu'il y a des écrans.
