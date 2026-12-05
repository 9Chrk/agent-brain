# Synchronisation multi-machines

agent-brain est cloné dans `~/.agents` sur chaque machine (MacBook, PC fixe…). Le cerveau doit être à jour partout, sans bruit.

## 1. Au démarrage : pull

- En début de session, `git -C ~/.agents pull --ff-only` (fait par le hook de démarrage quand il est installé) ; s'il ramène des commits, le hook relance `brain apply --no-hooks` pour recomposer la charte et les skills. Un changement des gabarits de hooks demande un `brain apply` lancé par l'humain.
- Pour le dépôt de travail, la règle de pull est dans `git.md` §3.
- Si le pull échoue (modifications locales, divergence), je le signale et je ne force rien.

## 2. Commit / push seulement si le contenu change réellement

- Je ne commit et ne pousse que lorsqu'un fichier a **réellement** changé (`git status --porcelain` non vide, diff non trivial).
- Pas de commit de pure horodatage, de réordonnancement, ni de fin de ligne.
- **Pas de mise à jour quotidienne** planifiée, ni pour agent-brain ni pour les skills.

✅ Une règle modifiée → branche, commit, push, PR.
❌ Un commit « sync » chaque matin sans changement.

## 3. Modifier agent-brain lui-même

agent-brain suit `git.md` comme n'importe quel dépôt : branche + PR, jamais directement sur `main`. Une modification de règle ou de hook ne sert jamais à débloquer l'agent (voir la charte globale).

## 4. Collaborateur

Cas secondaire : un coffre ou un dépôt partagé avec un collaborateur qui utilise le même système et l'alimente avec moi.

- Chacun travaille sur ses branches et passe par des PR ; pas de push direct sur la branche principale partagée.
- Pull et résolution des conflits : `git.md` §3.
- Les préférences **personnelles** (`da-personnelle.md`, coffre personnel) restent propres à chacun ; seul le contenu commun est partagé.
- Co-auteurs : uniquement les humains réels (`git.md` §4).
