---
status: brouillon
projet: {{NOM_PROJET}}
themes: [clair]
---
# Direction artistique — {{NOM_PROJET}}

> Gabarit de secours de `9chrk-art-direction` (le canonique est `templates/DA.md.template`).
> `status: validée` uniquement après accord explicite de l'utilisateur.

## 1. Intention
- **Trois adjectifs** :
- **Ce que ça n'est PAS** (trois anti-adjectifs) :
- **Public et émotion visée** :
- **À la première seconde, on comprend que** : (décision G5)

## 1 bis. Parcours principaux
Les parcours qui portent l'intention, en diagramme Mermaid (jamais en ASCII) :

```mermaid
flowchart LR
  A[Arrivée] --> B[Action principale]
  B --> C[Résultat visible]
```

## 2. Références retenues
| Référence | Lien | Ce qu'on prend | Ce qu'on rejette |
|---|---|---|---|

Captures dans `docs/design/refs/`.

## 3. Palette
Primitives (échelles 50 → 950) et tokens sémantiques : `docs/design/tokens.json` (source de vérité).
Répartition : 60 % neutres · 30 % surfaces · 10 % accent.

### Contrastes vérifiés
<!-- coller ici la sortie de : contrast.py --tokens docs/design/tokens.json --markdown -->

## 4. Thèmes
Thèmes retenus et justification (outil pro pour clients/entreprises : pas de mode sombre).

## 5. Typographie
Familles (1 à 2, justifiées, pas une police sur-utilisée par les IA), échelle (ratio), graisses, interlignage,
chiffres tabulaires pour les données.

## 6. Espacement, grille, formes
Base 4 ou 8 px · breakpoints · largeur max · rayons · bordures · élévation.

## 7. Iconographie
Un seul jeu, un style, des tailles fixes.

## 8. Motion
Durées, courbes, chorégraphie ; `prefers-reduced-motion` respecté. Sobre, cinématique, jamais de bruit.

## 9. Composants et états
Défaut · survol · focus · actif · désactivé · chargement · vide · erreur.

## 10. Voix et microcopy
Ton, tutoiement/vouvoiement, messages d'erreur types.

## 11. Interdits du projet (« on ne fait pas ça ici »)
-

## 12. Définition de « terminé » visuelle
-
