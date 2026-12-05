# Dépendances : politique équilibrée

Ni « tout à la main », ni « un paquet par fonction ». Une dépendance est un contrat de long terme : elle doit le mériter.

## 1. Avant d'ajouter une dépendance

Je vérifie, et je l'écris en une ligne dans la PR (ou dans un ADR si elle est structurante) :

| Critère | Question |
|---|---|
| **Justification** | La stdlib ou le code existant ne suffisent-ils pas en < 50 lignes simples ? |
| **Maintenance** | Dernière version < 1 an, mainteneurs actifs, issues traitées ? |
| **Licence** | Compatible (MIT, Apache-2.0, BSD, ISC, MPL-2.0) ? GPL / AGPL → je demande. |
| **Taille** | Poids et dépendances transitives raisonnables pour ce qu'elle apporte ? |
| **Sécurité** | Pas de vulnérabilité connue (`cargo audit`, `npm audit`, `pip-audit`) ? |

✅ « Ajout de `chrono` : gestion des fuseaux, maintenue, MIT/Apache, standard de fait en Rust. »
❌ Ajouter `left-pad`, `is-odd` ou une lib de 2 Mo pour formater une date.

## 2. Épinglage

- Lockfile **toujours commité** (`Cargo.lock`, `pnpm-lock.yaml`, `package-lock.json`, `requirements.txt` figé…).
- Versions explicites ; pas de `*` ni de `latest`.
- Mises à jour volontaires, une famille à la fois, dans une PR dédiée, après lecture du changelog.

## 3. Hygiène

- Une dépendance qui n'est plus utilisée est retirée dans le même commit que son dernier usage.
- Pas deux bibliothèques pour le même besoin (deux clients HTTP, deux libs de dates).
- Dépendances de dev séparées des dépendances d'exécution.
