# Diagrammes : Mermaid, jamais d'ASCII

Toute architecture, tout flux, toute relation montrée dans un document (README, ADR, spec, DA, plan, règles) est un **vrai diagramme**, jamais un schéma ASCII bricolé.

## 1. Format

- **Mermaid** dans un bloc ```` ```mermaid ```` : rendu natif sur GitHub et dans Obsidian, versionné comme du texte.
- Un diagramme = une idée. Au-delà de ~15 nœuds, je découpe en plusieurs diagrammes.
- Libellés en français, identifiants courts ; les noms de code (modules, fonctions, tables) restent en anglais, comme dans le code.

## 2. Le bon type pour le bon sujet

| Sujet | Type Mermaid |
|---|---|
| Architecture, modules, composants | `flowchart` (ou `C4Context` / `C4Container`) |
| MVC, entités, classes | `classDiagram` |
| Parcours, appels entre couches, API | `sequenceDiagram` |
| Cycle de vie, états d'un objet ou d'un écran | `stateDiagram-v2` |
| Données, schéma de base | `erDiagram` |
| Phases, planning | `gantt` ou `timeline` |

✅
```mermaid
sequenceDiagram
    participant V as view
    participant C as controller
    participant M as model
    V->>C: cancelBooking(id)
    C->>M: booking.cancel()
    M-->>C: BookingCancelled
    C-->>V: liste rechargée
```

❌
```text
view --> controller --> model
   \______ rechargement ______/
```

## 3. Arborescence de fichiers

L'arbre de fichiers (`📂 Structure du projet`) peut rester un bloc `text` commenté. Il **ne remplace jamais** le diagramme d'architecture : les deux coexistent.

## 4. Tenus à jour

Un diagramme se met à jour **dans le même commit** que le code qu'il décrit. Un diagramme faux est pire qu'aucun diagramme : si je change un flux, une relation ou un état, je cherche les diagrammes qui le montrent (`rg -l '```mermaid' docs README.md`) et je les corrige.
