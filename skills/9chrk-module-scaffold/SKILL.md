---
name: 9chrk-module-scaffold
description: À utiliser quand on ajoute une nouvelle fonctionnalité ou capacité métier à un projet (Rust, TypeScript/React ou Python) et qu'aucun module n'existe encore pour elle, quand on demande « crée le module X », « ajoute la fonctionnalité Y », ou quand du code métier s'apprête à être écrit dans un fichier fourre-tout (utils, helpers, main) au lieu d'un module dédié.
---

# 9chrk-module-scaffold

Une fonctionnalité = un module vertical (décisions F1, F3, F5). Chaque module a la même forme, si bien qu'un
agent peut travailler dessus sans casser les autres :

```text
src/modules/<fonctionnalité>/
├── model       entité, invariants, erreurs métier, port de dépôt (trait / interface) — aucune I/O
├── controller  cas d'usage : orchestrent le modèle via le port, aucune logique d'affichage
├── view        présentation : composant React, DTO d'API ou sortie CLI — aucune règle métier
├── tests       règles du modèle + cas d'usage avec un dépôt en mémoire
├── index       API publique : SEUL point d'import autorisé depuis l'extérieur
└── README.md   rôle du module + diagrammes Mermaid (classDiagram du MVC, sequenceDiagram du cas d'usage)
```

## Procédure

1. **Nommer** la fonctionnalité en anglais, au singulier, par sa capacité métier : `booking`, `time-slot`,
   `invoice` (❌ `utils`, `manager`, `data`). Vérifier qu'aucun module existant ne la couvre déjà
   (`ls src/modules/`) ; si oui, l'étendre au lieu d'en créer un second.
2. **Générer** depuis la racine du projet :
   ```sh
   sh "${AGENTS_HOME:-$HOME/.agents}/skills/9chrk-module-scaffold/scripts/scaffold.sh" \
     --lang rust|ts|python --name time-slot [--root DOSSIER] [--dry-run]
   ```
   Dossier par défaut : `src/modules` (Rust dans un projet Tauri : `src-tauri/src/modules` ; Python :
   `src/<paquet>/modules`). Rust : le module est déclaré dans `modules/mod.rs` (vérifier `mod modules;` à la
   racine de la crate). Idempotent : rien n'est écrasé.
3. **Remplacer le générique par le vrai métier** : l'entité `<Nom>` avec `id` + `name` est un exemple
   compilable et testé, pas une cible. Garder la structure, les docstrings en français, le code en anglais.
4. **Diagrammes** (décision K) : adapter le `classDiagram` et le `sequenceDiagram` du `README.md` du module
   au vrai métier, et ajouter le module au `flowchart` d'architecture du README du projet (le script le
   rappelle). Jamais de schéma ASCII (`9chrk-diagrams`).
5. **Tests d'abord** sur le modèle (TDD) : chaque règle métier a son test, y compris l'état après action.
6. **Brancher l'infrastructure** : l'implémentation réelle du port (base, HTTP, fichiers) va dans
   `src/infra/`, le câblage dans `src/app/`. Jamais l'inverse.
7. **Vérifier** : `sh scripts/check.sh` vert, `mermaid-check.mjs` vert sur le module et le README, puis ADR si le module introduit une décision structurante
   (`9chrk-adr`).

## Règles d'architecture
- Sens des dépendances : `view → controller → model` ; `model` n'importe que `core`.
- Un module en importe un autre **uniquement via son index** (❌ `modules/booking/model/booking`).
  Pas de dépendance circulaire ; si deux modules s'appellent mutuellement, extraire la notion commune
  dans `core` ou un troisième module.
- Fichier ≤ 300 lignes, fonction ≤ 50 lignes : au-delà, découper (`model/` devient un dossier).
- MVC « pas strict » (F1) : ajouter `service/`, `repository/`, `adapter/` dans le module quand le besoin
  est réel, en le documentant dans l'index.

## Critères de sortie
- [ ] Module créé au bon endroit, nom métier en anglais, exemple générique remplacé.
- [ ] Tests du modèle et des cas d'usage verts ; `scripts/check.sh` vert.
- [ ] Aucun import profond depuis un autre module ; index à jour.
- [ ] Diagrammes du module et diagramme d'architecture du projet à jour.

## Exemples
✅ « Ajoute l'annulation de réservation » → la capacité appartient à `booking` : étendre son modèle
(`cancel`), son contrôleur et ses tests, pas de nouveau module.
✅ « Ajoute la gestion des créneaux » → `scaffold.sh --lang rust --name time-slot`.
❌ Une fonction `cancel_booking` ajoutée dans `src/utils.rs`.
❌ Une vue React qui calcule elle-même si une réservation est annulable (règle métier dans la vue).
