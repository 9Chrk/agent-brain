# Module __PASCAL__

Capacité métier : à décrire en une phrase (remplacer l'exemple générique `id` + `name`).
API publique : l'index du module, seul point d'import autorisé depuis l'extérieur.

## Modèle (MVC)

```mermaid
classDiagram
  class __PASCAL__ {
    +id
    +name
    +create(id, name)
  }
  class __PASCAL__Error {
    <<enumeration>>
    EmptyName
    NotFound
  }
  class __PASCAL__Repository {
    <<interface>>
    +save(item)
    +find(id)
    +all()
  }
  class __PASCAL__Service {
    +create(name)
    +get(id)
    +list()
  }
  class __PASCAL__View
  __PASCAL__Service --> __PASCAL__Repository : utilise
  __PASCAL__Service ..> __PASCAL__ : crée
  __PASCAL__Service ..> __PASCAL__Error : renvoie
  __PASCAL__View ..> __PASCAL__ : affiche
```

## Cas d'usage principal

```mermaid
sequenceDiagram
  participant V as Vue
  participant S as __PASCAL__Service
  participant M as __PASCAL__
  participant R as Dépôt (infra)
  V->>S: create(name)
  S->>M: create(id, name)
  M-->>S: entité valide ou erreur
  S->>R: save(entité)
  V->>S: list()
  S-->>V: état après action
```

Diagrammes tenus à jour avec le code du module (skill `9chrk-diagrams`).
