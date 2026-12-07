# Constats — agent-brain

## Ouverts

### C-003 · `install.sh` fait un clone superficiel (`--depth 1`) qui casse `git merge upstream/main` sur un fork
- constat : dans `install.sh` ligne 25, `git clone --depth 1 "$REPO" "$DEST"` empêche ensuite un fork de fusionner facilement l’historique d’`upstream` (`refusing to merge unrelated histories` ou erreurs de shallow clone).
- piste : retirer `--depth 1` dans `install.sh` (le dépôt est léger) et gérer l’unshallow si nécessaire dans `brain upgrade` (T-008, T-013).

### C-004 · `brain update` ne met `sy` à jour que si `SYNAPSE_SRC` et `cargo` sont présents
- constat : un utilisateur final qui ne veut pas installer Rust ni cloner Synapse n’a aujourd’hui aucun moyen automatisé d’installer ou de tenir à jour la CLI `sy` depuis `brain` (`lib/brain/update.sh`).
- piste : détecter `sy` embarqué par l’app desktop Synapse, sinon proposer un téléchargement binaire vérifié par `SHA256SUMS` depuis les Releases GitHub (T-010).

### C-005 · Références personnelles restantes hors `brain.conf`
- constat : certaines skills (`9chrk-motion-design`, `9chrk-project-bootstrap`, `9chrk-readme-writer`), gabarits (`templates/README.md.template`) et l’exemple `EXTRA_VAULTS='ULBVault'` dans `README.md` mentionnent encore `Jawad`, `ULB`, `Arkanoid`, `ULB-StudyShare` ou `LIC Booking`.
- piste : neutraliser ces mentions et ajouter un contrôle automatique dans l’audit (T-012).

## Résolus

### C-002 · Les hooks installés gardent l'ancienne version jusqu'au prochain `brain apply`
- constat : un correctif mergé n'arrivait sur une machine qu'après un pull et un `brain apply` à la main (et une recompilation de sy pour Synapse).
- résolu par : T-005 (`brain update` lancé au démarrage de chaque session : pull, apply complet, recompilation de Synapse)

### C-001 · brain n'est pas vérifié par shellcheck
- résolu par : T-004 (shellcheck -x brain et lib/brain dans lint_scripts)

<!-- Déplacer ici les constats résolus, avec une ligne « résolu par : … ». -->
