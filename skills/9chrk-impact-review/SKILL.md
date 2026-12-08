---
name: 9chrk-impact-review
description: À utiliser juste après avoir implémenté ou modifié une fonctionnalité, une action utilisateur (bouton, formulaire, suppression, annulation), un écran, un composant ou une règle métier, et avant de déclarer la tâche terminée, de commiter le dernier morceau ou d'ouvrir la PR — y compris quand « ça marche » et que les tests passent.
---

# 9chrk-impact-review

Une fonctionnalité ne s'arrête pas à son périmètre strict (principe J). Exemple vécu (application de réservation) :
l'annulation de réservation fonctionnait, mais **l'écran après annulation était faux** — les données
n'étaient pas rechargées. L'état « après » fait partie de la fonctionnalité. Travailler comme un ingénieur
le ferait sans IA : structuré, cohérent, articulé avec le reste.

## Procédure

1. **Lister ce qui touche au changement** :
   ```sh
   python3 "${AGENTS_HOME:-$HOME/.agents}/skills/9chrk-impact-review/scripts/related.py"
   ```
   (fichiers modifiés depuis la base + non commités ; `--base REF` ou des fichiers en arguments sinon).
   Pour chaque fichier : qui l'importe, quels tests le couvrent, les vues du même module, les composants
   similaires ailleurs et les diagrammes Mermaid qui le décrivent. C'est une heuristique : **ouvrir et lire** chaque entrée pertinente.
2. **Dérouler la checklist** ci-dessous, point par point, sur le vrai comportement (lancer l'app ou les
   tests, pas seulement relire le diff).
3. **Corriger** ce qui est trouvé (dans la même branche si c'est la même fonctionnalité, sinon
   `9chrk-plan add`) ; ajouter les tests qui auraient attrapé le problème.
4. **Rendre compte** en 3 à 6 lignes dans le bilan : ce qui a été vérifié, ce qui a été corrigé, ce qui
   reste (tâche créée).

## Checklist

**État après l'action**
- [ ] Après l'action (créer, modifier, supprimer, annuler, valider), l'écran affiche le **nouvel état** :
      données rechargées ou cache invalidé, listes, compteurs, badges, totaux à jour.
- [ ] Les autres écrans qui montrent la même donnée sont à jour aussi (liste ↔ détail ↔ tableau de bord).
- [ ] États intermédiaires et d'échec : chargement, erreur réseau, refus métier → message clair, rien de
      cassé, possibilité de réessayer ; double clic sans double action.
- [ ] Navigation après l'action : où l'utilisateur atterrit-il ? Retour arrière cohérent ?

**Cohérence avec l'existant**
- [ ] Un élément similaire existe-t-il déjà (liste « Composants similaires ») ? Même composant, mêmes
      tokens, même placement, même libellé, même comportement — ou réutilisation directe.
- [ ] Nouveau bouton : à quoi sert-il, avec quoi interagit-il, où est-il placé (cohérent avec la maquette
      et les autres écrans), que se passe-t-il après le clic, est-il désactivé quand l'action est impossible ?
- [ ] Vocabulaire identique partout (pas « Annuler » ici et « Supprimer » là pour la même action).

**Effets sur le reste du système**
- [ ] Chaque importeur listé fonctionne encore avec le nouveau contrat (signature, type, erreur).
- [ ] Les règles métier dépendantes (quotas, créneaux libérés, notifications, historique) suivent.
- [ ] Données persistées : migration, compatibilité des anciennes données, contraintes d'intégrité.
- [ ] Permissions : qui a le droit de faire cette action ? Est-ce vérifié côté back-end ?

**Qualité**
- [ ] Tests : au moins un test sur l'état après action ; aucun fichier modifié sans test lié (⚠️ du script).
- [ ] Docs touchées à jour : README (si commande/écran visible), ADR (si décision), captures
      (`9chrk-mockups`), CHANGELOG.
- [ ] **Diagrammes Mermaid** listés par le script relus et mis à jour (nouveau module, dépendance,
      appel, état ou table) ; `mermaid-check.mjs` vert ; aucun schéma ASCII introduit (`9chrk-diagrams`).
- [ ] `sh scripts/check.sh` vert.

## Exemples
✅ Ajout de « Annuler la réservation » → vérifié : liste rechargée, compteur « réservations à venir »
décrémenté sur le tableau de bord, créneau redevenu libre pour les autres, bouton absent pour une
réservation passée, même style que le bouton « Supprimer » existant, test sur l'état après annulation.
❌ « Le endpoint renvoie 200 et le test unitaire passe, c'est terminé. »
❌ Nouveau formulaire avec ses propres styles alors qu'un `FormField` existe déjà.
