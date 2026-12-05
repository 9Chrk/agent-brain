---
status: brouillon
---
# Maquettes

> `status: validée` uniquement après accord explicite de l'utilisateur (critère de la phase 5).

## Carte des parcours

```mermaid
flowchart LR
  accueil[accueil.html] -->|« Réserver »| creneaux[creneaux.html]
  creneaux -->|valide| confirmation[confirmation.html]
  confirmation -->|« Annuler »| liste[Liste rechargée]
```

## Parcours couverts
| Parcours | Écrans (fichiers) | État |
|---|---|---|
| Ex. Réserver un créneau | `accueil.html` → `creneaux.html` → `confirmation.html` | brouillon |

## États montrés par écran
Défaut · vide · chargement · erreur · après action (ex. liste rechargée après annulation).

## Décisions de placement
- Action principale : …
- Navigation : …

## Retours de l'utilisateur
- AAAA-MM-JJ : …
