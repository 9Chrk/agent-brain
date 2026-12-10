# Constats — agent-brain

## Ouverts

### C-006 · `self-protect` bloque une commande qui *cite* une commande brain entre accents graves
- constat : un texte Markdown passé à une commande (corps de PR, édition de `CHANGELOG.md` par script) contenant « \`brain upgrade\` » est pris pour une exécution, car l'accent grave fait partie des débuts de commande reconnus par `run_pattern`. Contournement : éditer ces fichiers avec l'outil d'édition, passer les corps de PR par fichier.
- piste : ignorer les accents graves dans un argument entre guillemets ou un heredoc (T-021, durcissement des hooks), avec un cas de test ; modification de hook à valider par le développeur.
- proposition (T-021, non appliquée, en attente de validation) : dans `run_pattern`, ne plus compter l'accent grave comme début de commande ; la substitution `$(…)` reste couverte. Risque accepté : une exécution par accents graves (forme obsolète) ne serait plus détectée par cette heuristique, `sy guard` et la protection des chemins restant actifs.

## Résolus

### C-003 · `install.sh` fait un clone superficiel (`--depth 1`) qui casse `git merge upstream/main` sur un fork
- constat : dans `install.sh` ligne 25, `git clone --depth 1 "$REPO" "$DEST"` empêche ensuite un fork de fusionner facilement l’historique d’`upstream` (`refusing to merge unrelated histories` ou erreurs de shallow clone).
- piste : `brain upgrade` (T-008, #59) gère déjà `--unshallow` avant fusion ; reste à retirer `--depth 1` dans `install.sh` (T-013).
- résolu par : T-013 (#72) — `install.sh` clone sans `--depth 1` et accepte `--repo`.

### C-007 · GitHub Actions ne lance plus aucun job (facturation / quota)
- constat : depuis le 2026-12-08, tous les jobs échouent en 2 s sans démarrer ; les PR #56 à #66 ont été fusionnées sans CI.
- résolu par : T-023 (CI locale `scripts/ci-local.sh`, hôte + conteneur Linux via Colima, statuts `local-ci/*` publiés sur le commit ; workflows en déclenchement manuel).

### C-004 · `brain update` ne met `sy` à jour que si `SYNAPSE_SRC` et `cargo` sont présents
- constat : un utilisateur final qui ne veut pas installer Rust ni cloner Synapse n’avait aucun moyen automatisé d’installer ou de tenir à jour la CLI `sy` depuis `brain` (`lib/brain/update.sh`).
- résolu par : T-010 (`brain install-sy`, `SYNAPSE_CHANNEL=auto|release|source|off`, vérification `SHA256SUMS` et protection `.app`)

### C-005 · Références personnelles restantes hors `brain.conf`
- constat : certaines skills (`9chrk-motion-design`, `9chrk-project-bootstrap`, `9chrk-readme-writer`), gabarits (`templates/README.md.template`) et l’exemple `EXTRA_VAULTS='ULBVault'` dans `README.md` mentionnent encore `Jawad`, `ULB`, `Arkanoid`, `ULB-StudyShare` ou `LIC Booking`.
- résolu par : T-012 (#56)

### C-002 · Les hooks installés gardent l'ancienne version jusqu'au prochain `brain apply`
- constat : un correctif mergé n'arrivait sur une machine qu'après un pull et un `brain apply` à la main (et une recompilation de sy pour Synapse).
- résolu par : T-005 (`brain update` lancé au démarrage de chaque session : pull, apply complet, recompilation de Synapse)

### C-001 · brain n'est pas vérifié par shellcheck
- résolu par : T-004 (shellcheck -x brain et lib/brain dans lint_scripts)

<!-- Déplacer ici les constats résolus, avec une ligne « résolu par : … ». -->
