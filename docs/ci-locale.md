# CI locale (sans GitHub Actions)

GitHub Actions dépend d'un quota : quand il est épuisé ou que la facturation bloque, tous les
jobs passent au rouge sans avoir tourné. La vérification de référence est donc **locale** :
`scripts/ci-local.sh` rejoue les mêmes jobs que les workflows, sur le poste et dans un
conteneur Linux, puis peut publier le résultat comme statut de commit sur la PR.

```mermaid
flowchart LR
    A[scripts/ci-local.sh] --> B[clone propre du commit HEAD]
    B --> C[hôte : ci/steps.sh CI_HOST_JOBS]
    B --> D[conteneur Linux ci/Dockerfile : ci/steps.sh CI_LINUX_JOBS]
    C --> E{tous verts ?}
    D --> E
    E -->|--report| F[statut GitHub local-ci/host et local-ci/linux]
    E --> G[journaux ~/.cache/ci-local/NOM/logs]
```

## Utilisation

```bash
sh scripts/ci-local.sh              # hôte + Linux en parallèle
sh scripts/ci-local.sh linux        # conteneur seul
sh scripts/ci-local.sh --report     # publie local-ci/<cible> sur le commit (gh requis)
sh scripts/ci-local.sh --worktree   # inclut les modifications suivies non commitées
```

- **Prérequis** : Docker. Sur macOS, `brew install colima docker docker-buildx`, puis
  déclarer le greffon buildx de Homebrew dans `~/.docker/config.json` :
  `"cliPluginsExtraDirs": ["/opt/homebrew/lib/docker/cli-plugins"]`. Le script démarre
  Colima s'il est arrêté. Sans Docker, la cible `host` fonctionne seule.
- **Fidélité** : le test porte sur un clone propre du commit (pas sur le dossier de travail),
  avec la même URL `origin` qu'un checkout de CI.
- **Caches** : volume Docker `ci-local-<nom>-cache` et `~/.cache/ci-local/<nom>/host`.
- **Image** : étiquetée par l'empreinte de `ci/Dockerfile`, reconstruite quand il change
  (`--rebuild` pour forcer).
- **Statut GitHub** : `--report` utilise l'API des statuts de commit (`gh api`), qui ne
  consomme aucune minute d'Actions.

## Ce qui reste hors de portée

Un Mac ne peut pas lancer de conteneur Windows. Les jobs Windows se vérifient sur une machine
Windows (Git Bash) avec `sh scripts/ci-local.sh host`, ou en relançant un workflow GitHub à la
main (`workflow_dispatch`) quand le quota le permet.

## Adopter la CI locale dans un projet

Gabarits dans `templates/ci-local/` : copier `ci-local.sh` dans `scripts/`, puis
`local.conf`, `steps.sh`, `steps-lib.sh` et `Dockerfile` dans `ci/`, et remplir les
placeholders. Les workflows GitHub restent dans le dépôt en déclenchement manuel.
