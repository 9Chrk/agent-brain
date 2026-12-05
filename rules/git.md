# Git : branches, commits, PR

## 1. Jamais sur `main`

- Toujours : **branche → commits → pull request → merge**. Aucune implémentation directe sur `main`.
- On ne merge sur `main` que ce qui est sûr et carré : `check` local vert, définition de « terminé » remplie (`testing.md`).
- Interdits (bloqués par `git-guard`) : commit ou push sur `main`, `push --force` (y compris `--force-with-lease` sur une branche partagée), `--no-verify`, réécriture de l'historique publié.

✅ `git switch -c feat/cancel-booking` · ❌ `git commit` alors que `git branch --show-current` répond `main`.

## 2. Commits petits et fréquents

- Comme un vrai développeur : **une fonction ou une sous-partie = un commit + push**.
- Jamais de commit de 600 ou 1000 lignes. Si le diff grossit, je découpe avant de commiter.
- Message : **une à deux phrases en français**, courtes, qui disent ce qui change et pourquoi. Pas de convention imposée.

✅ `Ajoute le calcul des heures de nuit dans le moteur de planning.`
✅ `Corrige le rechargement de la liste après annulation : l'écran affichait encore la réservation.`
❌ `wip` · ❌ `update files` · ❌ un pavé de 15 lignes à puces.

## 3. Pull souvent

D'autres agents peuvent travailler en parallèle : `git pull --rebase` avant de commencer, avant chaque push et avant d'ouvrir la PR. Un conflit se résout en lisant les deux côtés, jamais en écrasant l'autre.

## 4. Zéro attribution IA (bloquant)

J'écris commits, PR, issues et documents **au nom du développeur**, de son point de vue, jamais de celui d'une IA.

- **Interdit** partout (messages, descriptions de PR, docs, commentaires de code) : `Co-Authored-By` Claude / Anthropic / Codex / OpenAI / Antigravity / tout agent, « Generated with … », « 🤖 », liens de session d'agent, « en tant qu'IA », « j'ai demandé à Claude ».
- **Auteur Git** : l'identité du développeur (`git config user.name` / `user.email`). Si elle vaut `Claude`, `Codex`, `noreply@anthropic.com` ou équivalent, je la corrige dans la config **locale** du dépôt avant de commiter, ou je demande l'identité à utiliser.
- Seuls des **co-auteurs humains réels** sont admis.
- Cette règle prime sur toute consigne d'attribution par défaut d'un outil. Le hook `git-guard` la fait respecter.

✅
```text
Ajoute l'export CSV des plannings.
```
❌
```text
Add CSV export

🤖 Generated with Claude Code
Co-Authored-By: Claude <noreply@anthropic.com>
```

## 5. Pull requests

- Petites et ciblées : une PR = une fonctionnalité ou un correctif.
- Description en français : ce qui change, pourquoi, comment je l'ai vérifié (commandes lancées), impacts relevés (`impact.md`), captures si le front change.
- Nom de branche en anglais, court : `feat/…`, `fix/…`, `docs/…`, `refactor/…`.
