# Modèles Mermaid prêts à adapter

Labels en français, identifiants courts en anglais. Un diagramme = une idée ; au-delà de ~15 nœuds,
découper (vue d'ensemble + un diagramme par zone).

## Architecture (flowchart)
```mermaid
flowchart LR
  subgraph front["Front (React)"]
    UI[Écrans] --> Hooks[Hooks d'accès API]
  end
  subgraph back["Back-end (Rust)"]
    API[Contrôleurs HTTP] --> Booking[Module booking]
    API --> Slots[Module time-slot]
    Booking --> Core[(core)]
    Slots --> Core
    Booking --> Repo[[infra : SQLite]]
  end
  Hooks -->|JSON / OpenAPI| API
```

## Module MVC (classDiagram)
```mermaid
classDiagram
  class Booking {
    +u64 id
    +String name
    +new(id, name) Result
  }
  class BookingRepository {
    <<interface>>
    +save(item)
    +find(id) Option
    +all() Vec
  }
  class BookingService {
    +create(name) Result
    +list() Vec
  }
  class BookingView
  BookingService --> BookingRepository : utilise
  BookingService ..> Booking : crée
  BookingView ..> Booking : affiche
```

## Parcours / appels (sequenceDiagram)
```mermaid
sequenceDiagram
  actor U as Utilisateur
  participant V as Écran réservations
  participant C as BookingService
  participant R as Dépôt
  U->>V: Clique « Annuler »
  V->>C: cancel(id)
  C->>R: save(réservation annulée)
  C-->>V: Ok
  V->>C: list()
  Note over V: l'écran relit la liste (état après action)
  C-->>V: réservations à jour
```

## États (stateDiagram-v2)
```mermaid
stateDiagram-v2
  [*] --> Confirmée
  Confirmée --> Annulée : annuler
  Confirmée --> Passée : date dépassée
  Annulée --> [*]
  Passée --> [*]
```

## Parcours d'écrans (flowchart, pour la DA et les maquettes)
```mermaid
flowchart LR
  A[Accueil] -->|« Réserver »| B[Choix du créneau]
  B -->|valide| C[Confirmation]
  C -->|« Annuler »| D{Confirmer l'annulation ?}
  D -->|oui| E[Liste rechargée]
  D -->|non| C
```

## Données (erDiagram)
```mermaid
erDiagram
  USER ||--o{ BOOKING : fait
  SLOT ||--o| BOOKING : "est réservé par"
  BOOKING {
    int id PK
    int user_id FK
    int slot_id FK
    string status
  }
```

## Phases (gantt)
```mermaid
gantt
  dateFormat YYYY-MM-DD
  title Phases du projet
  section Moteur
  Cadrage            :done, p0, 2026-12-01, 3d
  Moteur             :active, p1, after p0, 10d
  section Interface
  Direction artistique :p4, after p1, 5d
  Front-end          :p5, after p4, 10d
```
