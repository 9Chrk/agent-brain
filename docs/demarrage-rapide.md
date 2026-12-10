# Démarrer en 5 minutes

Le parcours complet sur une machine neuve : `agent-brain` règle tes agents (Claude Code, Codex…), Synapse range ce qu'ils apprennent dans tes coffres Obsidian.

```mermaid
flowchart LR
  A[1. Forker et installer agent-brain] --> B[2. Installer Synapse et sy]
  B --> C[3. Vérifier la première session]
  C --> D[4. Mises à jour]
  D --> E[5. Deuxième machine]
```

Prérequis : `git` et un shell POSIX (macOS, Linux, ou Git Bash / WSL sous Windows). Le reste est facultatif ; `brain doctor` dit ce qui manque.

## 1. Forker et installer agent-brain

1. Sur GitHub, **forke** `9Chrk/agent-brain` : ton fork garde tes réglages partagés (`brain.conf`, règles, DA) et se synchronise entre tes machines.
2. Installe-le depuis ton fork :

   ```bash
   curl -fsSL https://raw.githubusercontent.com/9Chrk/agent-brain/main/install.sh | sh -s -- --repo https://github.com/<toi>/agent-brain.git
   ```

   Le script clone ton fork dans `~/.agents` (avec tout l'historique, pour pouvoir tirer l'amont plus tard) puis lance le questionnaire.
3. Au premier écran, choisis un point de départ :
   - **Dev complet** (recommandé) : méthode, mémoire technique, Synapse et garde-fous ;
   - **Découverte** : charte de base et quelques skills, sans Obsidian ni Synapse ;
   - **Tout inclus** : tous les modules, deux coffres, Synapse et MCP ;
   - **Sur mesure** : les valeurs par défaut, à régler écran par écran.

   Chaque écran suivant est pré-rempli ; Entrée garde la valeur proposée.
4. Personnalise `~/.agents/brain.conf` (identité GitHub, préfixes de skills, chemins exemptés), puis commite-le sur ton fork.

Tu changeras de préréglage plus tard avec `brain profile use <nom>` (l'ancien profil est sauvegardé).

## 2. Installer Synapse et la CLI `sy`

1. Télécharge l'installeur de Synapse (page *Releases* du dépôt Synapse) et lance l'app. Au premier démarrage, elle propose de reprendre tes coffres et ton dossier Obsidian depuis `agent-brain` : accepte.
2. Dans **Réglages**, active le lancement au démarrage : la capture continue même app fermée.
3. Installe la CLI `sy`, utilisée par les hooks de capture et le serveur MCP :

   ```bash
   ~/.agents/brain install-sy
   ```

   Le binaire est vérifié par SHA-256 puis posé dans `~/.local/bin/sy`.
4. Les agents accèdent aux coffres par le serveur MCP natif `sy mcp` (`search_memory`, `get_project_context`, `read_note`, `propose_note`), sans Node.js. `brain apply` le branche dès que `sy mcp` est disponible.

## 3. Vérifier la première session

Ouvre une session Claude Code ou Codex dans un projet, puis :

```bash
~/.agents/brain status
~/.agents/brain doctor
sy doctor
```

- `brain status` montre ce qui est branché (charte, skills, hooks, coffres).
- `brain doctor` vérifie les prérequis, les liens, les JSON des hooks et les diagnostics de capture.
- `sy doctor` vérifie le profil Synapse, les coffres et les presets.
- `brain stats` résume ensuite ce que les hooks ont bloqué ou signalé.

## 4. Comprendre les mises à jour

| Quoi | Comment | Quand |
|---|---|---|
| Ton fork sur cette machine | `brain update` : `git pull --ff-only` puis réapplication | tout seul, au début de chaque session |
| Les nouveautés de l'amont (`9Chrk/agent-brain`) | `brain upgrade` : fusion d'`upstream/main` en protégeant `brain.conf`, puis réapplication | quand tu le décides |
| Synapse | nouvel installeur depuis la page *Releases* (la mise à jour intégrée en 1 clic arrive avec Synapse T-003) | à chaque version |
| La CLI `sy` | `brain install-sy` (ou recompilation automatique si `SYNAPSE_SRC` pointe un clone) | après une mise à jour de Synapse |

`brain upgrade` demande une identité git configurée (`git config --global user.name` et `user.email`) ; il s'arrête proprement sinon.

## 5. Ajouter une deuxième machine

1. Installe ton fork comme à l'étape 1 (même commande `--repo`).
2. Réponds au questionnaire : ce qui est propre à la machine reste dans `~/.config/agent-brain/` (`profile.conf`), ce qui est partagé vient du fork.
3. Pour les coffres, donne l'URL git de chaque coffre existant quand le questionnaire la demande : il est cloné au lieu d'être recréé.
4. Installe Synapse et `sy` (étape 2). La synchronisation Git des coffres se règle dans **Coffres** (tirer avant de pousser).

Ensuite, chaque session aligne `~/.agents` tout seul. Détails : [`rules/sync.md`](../rules/sync.md).

## En cas de souci

- `brain doctor` d'abord : il nomme la cause et la commande à lancer.
- Un hook bloque à tort : seul un humain crée `.agent-brain/skip` dans le projet (une ligne par hook, avec la raison).
- Tout retirer : `brain uninstall` (les coffres et le profil sont conservés).
