---
name: 9chrk-adr
description: À utiliser quand une décision structurante est prise ou remise en cause dans un projet — choix de stack, de base de données, de format, de protocole, d'architecture, de découpage en modules, de dépendance majeure, de licence, abandon d'une approche — ou quand une ADR existante devient fausse après un changement, ou quand on demande « pourquoi a-t-on fait ça ? ».
---

# 9chrk-adr

Toute décision structurante laisse une trace : une ADR numérotée dans `docs/adr/`, **tenue à jour**
(décision F8). Une ADR fausse est pire qu'une ADR absente.

```sh
ADR="${AGENTS_HOME:-$HOME/.agents}/skills/9chrk-adr/scripts/adr.sh"
sh "$ADR" new "Persistance : SQLite plutôt que fichiers JSON"   # → docs/adr/0002-persistance-….md
sh "$ADR" status 2 acceptée
sh "$ADR" supersede 2 5      # 0002 « remplacée » par 0005, liens croisés
sh "$ADR" list               # index : docs/adr/README.md, régénéré à chaque commande
```

## Quand en écrire une
| Oui | Non |
|---|---|
| Choix de stack, de base, de format de données, de protocole | Renommer une variable |
| Découpage en modules, frontière entre deux modules | Corriger un bug sans changer d'approche |
| Dépendance majeure ajoutée ou retirée | Ajouter une petite dépendance utilitaire (→ `constats.md`) |
| Licence autre que MIT, abandon d'une approche testée | Préférence de style déjà dans les règles |

Doute ? Si un nouvel agent pourrait défaire la décision faute d'en connaître la raison : ADR.

## Procédure
1. **Avant** : `sh "$ADR" list` — une ADR existe-t-elle déjà sur ce sujet ? Si oui, la mettre à jour ou la
   remplacer (`supersede`), jamais en créer une contradictoire à côté.
2. `new "Titre"` (gabarit `templates/adr.md.template`, sinon `assets/adr.md`), puis remplir : contexte,
   **au moins deux options** réellement envisagées avec pour/contre, décision en une phrase + pourquoi,
   conséquences (y compris la dette acceptée et le signal qui ferait revoir la décision).
   Décision structurelle (modules, flux, données) : ajouter le **diagramme Mermaid** de l'état retenu
   (avant/après si utile) et mettre à jour le diagramme d'architecture du README dans le même commit
   (`9chrk-diagrams`, jamais d'ASCII).
3. Statut : `proposée` tant que l'utilisateur n'a pas tranché une décision qui lui revient ; `acceptée`
   quand elle est actée. Une décision technique courante que tu prends dans le cadre donné peut être
   écrite directement `--status acceptée`.
4. Commit dédié avec le code concerné (« ADR 0002 : SQLite pour la persistance locale »).
5. **Tenir à jour** : à chaque changement qui contredit une ADR, la mettre à jour ou la remplacer dans le
   même commit que le changement.

## Note Obsidian (proposée, jamais en silence)
Pour une décision qui peut resservir ailleurs (pattern, choix d'outil), **proposer** une note :
1. `sh "$ADR" obsidian 2 <projet>` imprime une note concise, taguée, liée à `[[00-Index/MEMORY]]`.
2. **L'annoncer** : « J'ajoute une note Obsidian `02-Architecture/<projet>-adr.md` : » + le contenu.
3. L'écrire via le MCP `obsidian` (ou `sy`), puis indiquer où elle est. Ne jamais écrire dans
   `00-Index/AUTO-INDEX.md`, `00-Index/QUALITE.md` ni les MOC générés.

## Critères de sortie
- [ ] ADR complète (contexte, ≥ 2 options, décision, conséquences), statut juste.
- [ ] `docs/adr/README.md` à jour (automatique) ; ancienne ADR liée si remplacée.
- [ ] Code, ADR et diagrammes concernés cohérents dans le même commit ; `mermaid-check.mjs docs/` vert.

## Exemples
✅ Passage de SQLite à PostgreSQL → `new "Persistance : PostgreSQL"` puis `supersede 2 5`.
❌ Modifier silencieusement la section Décision de l'ADR 0002 pour dire « PostgreSQL » (l'historique du
pourquoi est perdu).
❌ ADR avec une seule option : ce n'est pas une décision, c'est une description.
❌ Écrire la note Obsidian sans l'annoncer.
