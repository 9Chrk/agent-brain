<!--
  Mode d’emploi du plan → à copier dans docs/plan/README.md (avec les autres fichiers de templates/plan/).
  Aucun placeholder dans ce fichier : il est identique dans tous les projets.
-->

# Plan du projet

`docs/plan/` est la **seule** source de vérité sur l’avancement. Il remplace les anciens `task_plan.md`, `findings.md` et `progress.md` à la racine. Plusieurs agents (et moi) peuvent y travailler en parallèle : le format ci-dessous sert à ne jamais refaire un travail déjà fait ni se marcher dessus.

| Fichier | Contenu | Qui écrit |
| --- | --- | --- |
| `phases.md` | Phase courante et critères de sortie cochables (lu par les hooks) | l’agent qui remplit un critère |
| `a-faire.md` | Tâches à faire ou en cours, avec propriétaire et dépendances | tout agent |
| `fait.md` | Tâches terminées, avec la PR qui les a livrées | l’agent qui termine |
| `progression.md` | Journal daté, une entrée par session de travail | tout agent, en fin de session |
| `constats.md` | Découvertes, pièges, dettes, questions ouvertes | tout agent |

## Format d’une tâche

```markdown
### T-012 · Importer les fichiers CSV
- statut : à faire | en cours | bloquée | en revue
- propriétaire : — | <agent ou personne> @ <branche>
- dépend de : T-007, T-009 | —
- phase : 1
- critère de fin : la commande `import` charge un CSV de 10 000 lignes en < 1 s, tests verts
- notes : lien vers constats C-004
```

- **Identifiant** `T-NNN` : unique, jamais réutilisé, attribué en prenant le plus grand numéro de `a-faire.md` **et** `fait.md` + 1.
- **Une tâche = une responsabilité** ; si elle dépasse une PR, on la découpe.
- **Critère de fin** vérifiable (commande, test, capture), jamais « ça marche ».

## Protocole multi-agents

1. **Avant de commencer** : `git pull`, lire `phases.md`, puis `a-faire.md`. Ne prendre qu’une tâche `à faire` dont toutes les dépendances sont dans `fait.md`.
2. **Réserver** : passer la tâche en `en cours`, remplir `propriétaire : <agent> @ <branche>`, puis **commit + push immédiat** de ce seul changement. Si le push est refusé (quelqu’un a réservé entre-temps), pull et choisir une autre tâche.
3. **Ne jamais toucher** une tâche `en cours` appartenant à une autre branche. En cas de doute (tâche abandonnée depuis plusieurs jours), le signaler dans `constats.md` au lieu de la reprendre.
4. **Pendant** : noter tout piège ou décision dans `constats.md` (`C-NNN`) ; une décision structurante devient un ADR (`docs/adr/`).
5. **Terminer** : la PR mergée, déplacer la tâche de `a-faire.md` vers `fait.md` avec date et lien de PR ; cocher le critère correspondant de `phases.md` s’il y en a un.
6. **Fin de session** : ajouter une entrée à `progression.md`.

## Règles

- Ces fichiers sont courts : `fait.md` et `progression.md` s’archivent par année (`archive/fait-2026.md`) au-delà de 300 lignes.
- On écrit en français ; identifiants, chemins et commandes tels qu’ils sont dans le code.
- On ne supprime jamais une tâche : on la marque `abandonnée` dans `fait.md` avec la raison.
