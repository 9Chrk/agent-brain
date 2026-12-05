<!-- brain:auto Coffre personnel : préférences, cours, idées -->

## Auto-alimentation du Coffre Personnel (coffre `{{PERSONAL_VAULT}}`)
- Le coffre personnel est `{{PERSONAL_VAULT_PATH}}`. Passe par le serveur MCP `personal-vault` s'il est configuré, sinon écris directement dans ce dossier.
- **Détection proactive** : dès que l'utilisateur révèle une information durable sur lui-même au cours d'une conversation (préférence de workflow, nouvel outil adopté, contrainte matérielle, objectif personnel, notion de cours/théorie abordée, méthode de travail), enregistre-la **silencieusement** sans interrompre le fil de la réponse.
- **Où écrire** :
  - Préférences, habitudes, matériel, stack ou objectifs -> ajoute une puce datée dans `03-Ressources/profil-et-preferences.md`.
  - Concept théorique, mathématiques, cryptographie ou note de cours -> crée ou enrichis une fiche atomique dans `01-Cours/<nom-du-concept>.md` et ajoute son lien `[[01-Cours/<nom-du-concept>]]` dans `01-Cours/index-cours.md`.
  - Note rapide / idée en vrac -> dépose dans `00-Inbox/`.
- **Confidentialité absolue** : n'écris **jamais** de tokens OAuth, mots de passe, clés API, cookies de session ou données bancaires dans ce coffre.
- **Confirmation discrète** : ajoute simplement une petite mention entre crochets en fin de réponse uniquement lorsqu'une note a été enregistrée (ex. `[{{PERSONAL_VAULT}} mis à jour]`).
