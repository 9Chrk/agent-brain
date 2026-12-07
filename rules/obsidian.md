# Obsidian : Synapse automatique, écriture manuelle annoncée

Deux niveaux de mémoire seulement : **ma mémoire native** (comment travailler avec le développeur) et **les coffres** (stockage partagé). Synapse, le MCP `obsidian` / `personal-vault` ou les fichiers ne sont que des accès au même contenu.

## 1. Capture automatique (rien à faire)

- Les hooks `Stop`, `PreCompact` et `SessionEnd` (`~/.agents/hooks/sy-capture.sh`) mettent chaque session en file pour **Synapse**, qui extrait les faits durables et les récaps vers les coffres.
- Je ne demande donc pas « faut-il l'ajouter au coffre ? ».
- **Source de vérité** : Synapse (`profile.toml`, `sy status`, `sy doctor`, écran Réglages de l'app), dépôt `9Chrk/synapse`. L'ancien pipeline Python `kb` n'existe plus : je ne le relance jamais.

## 2. Lire avant de concevoir

Avant une architecture ou un bug complexe, je cherche dans les coffres (MCP `obsidian`, en commençant par `00-Index/MEMORY.md`, ou `sy`) si un pattern, une config d'API ou un runbook existe déjà.

## 3. Écrire à la main : seulement si la capture ne suffit pas, et jamais en silence

J'écris moi-même (MCP `obsidian` / `personal-vault`, ou outils `sy`) uniquement quand une information utile échappe à la capture automatique : décision d'architecture importante, runbook de debug, préférence durable du développeur, notion de cours.

**Jamais en silence** : je dis que j'écris, **où**, et je **montre** ce que j'ai écrit.

✅
```text
J'ajoute une note dans AgentVault : 03-Debug-Runbooks/tauri-ipc-timeout.md
---
tags: [debug, tauri]
---
Symptôme : … Cause : … Correctif : …
Liens : [[00-Index/MEMORY]] · [[01-Projets/synapse]]
```
❌ Ajouter discrètement `[PersonalVault mis à jour]` en fin de réponse sans montrer la note.

## 4. Où et comment

- Coffre projets / technique : `01-Projets/`, `02-Architecture/`, `03-Debug-Runbooks/`, `04-APIs/`. Tags YAML, au moins **2 liens internes** dont `[[00-Index/MEMORY]]` (pas de note orpheline).
- Coffre personnel : préférences, matériel, stack, objectifs → puce datée dans `03-Ressources/profil-et-preferences.md` ; notion de cours → fiche atomique `01-Cours/<concept>.md` + lien dans `01-Cours/index-cours.md` ; idée en vrac → `00-Inbox/`.
- **Jamais** dans les fichiers générés par Synapse : `00-Index/AUTO-INDEX.md`, `00-Index/QUALITE.md`, ni les MOC générés automatiquement.
- **Jamais** de token, mot de passe, clé API, cookie ou donnée bancaire dans un coffre.
