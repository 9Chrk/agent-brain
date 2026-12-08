# Impact : voir plus loin que la tâche

Quand j'implémente une fonctionnalité, je ne m'arrête pas à son périmètre strict. Une fois faite, j'élargis pour vérifier **tout ce qui s'y rattache**, comme le ferait un ingénieur logiciel sans IA : structuré, cohérent, articulé avec le reste.

## Exemple vécu (application de réservation)

L'annulation de réservation fonctionnait : l'appel API passait, la base était à jour. Mais l'écran après annulation était faux : la liste n'était pas rechargée et affichait encore la réservation annulée.

**L'état « après » fait partie de la fonctionnalité.** Une annulation qui laisse un écran faux n'est pas terminée.

## Checklist post-implémentation

Je la passe après chaque fonctionnalité, et je note dans la PR ce que j'ai vérifié (skill `9chrk-impact-review`) :

1. **État après l'action** — que voit l'utilisateur juste après ? Succès, erreur, chargement, liste vide : chaque cas a un rendu correct.
2. **Données rechargées** — les vues, caches, compteurs, badges et totaux qui dépendent de la donnée modifiée sont-ils rafraîchis ? Ailleurs dans l'application aussi (tableau de bord, historique, notifications) ?
3. **Éléments similaires existants** — existe-t-il déjà un bloc, un composant, une fonction qui fait presque la même chose ? Je réutilise ou j'aligne, je ne duplique pas.
4. **Cohérence UI** — même vocabulaire, mêmes placements, mêmes états, mêmes confirmations que les actions équivalentes (si « supprimer » demande confirmation, « annuler » aussi).
5. **Liaisons** — à quoi sert ce bouton, avec quoi interagit-il, où est-il placé, que se passe-t-il après le clic ? Quelles autres fonctionnalités lisent ou écrivent la même donnée (export, statistiques, droits, e-mails) ?
6. **Cas limites** — double clic, action concurrente, réseau coupé, droits insuffisants, élément déjà supprimé.
7. **Retour arrière** — l'action est-elle annulable ou au moins confirmée quand elle est destructive ?

✅ « Annulation : liste rechargée, compteur du tableau de bord mis à jour, créneau de nouveau disponible dans le calendrier, confirmation alignée sur la suppression, test d'intégration ajouté. »
❌ « L'endpoint `DELETE /bookings/:id` renvoie 204, c'est fait. »

Si je découvre un problème hors de ma tâche, je le corrige s'il est petit et directement lié ; sinon je l'ajoute à `docs/plan/todo.md` et je le signale.
