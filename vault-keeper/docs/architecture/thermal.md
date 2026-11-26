# Régulation thermique (Lot E1)

But : Vault Keeper tourne en tâche de fond et ne doit pas faire hurler les ventilateurs.
Une sonde **en lecture seule** (`crates/vk-system`) lit l'état de la machine ; un
**gouverneur pur** (même crate, aucune IO) en déduit un *régime* ; le moteur
(`crates/vk-engine/src/thermal.rs`) applique ce régime.

## Limite assumée

La vitesse réelle des ventilateurs **n'est pas lisible** sans droits administrateur
sur Apple Silicon (ni de façon portable ailleurs). On se fonde donc sur :

| OS | Signal thermique | Charge CPU | Secteur / batterie |
|---|---|---|---|
| macOS | `NSProcessInfo.thermalState` (nominal / fair / serious / critical) via `objc2-foundation` (API sûre) | `sysinfo` | `starship-battery` |
| Linux | max de `/sys/class/thermal/thermal_zone*/temp` (m°C) → niveau | `sysinfo` | `/sys/class/power_supply/*/{type,online,status,capacity}` |
| Windows | aucun (niveau `Unknown`) | `sysinfo` | `starship-battery` |

Seuils Linux (température max des zones) : < 70 °C `Nominal`, < 80 `Fair`, < 90 `Serious`, sinon `Critical`.
Tout ce qui ne se lit pas vaut `Unknown` / `None` : le gouverneur l'ignore (jamais d'erreur bloquante).

## Types (`vk-types/src/system.rs`, exportés en TS)

```rust
enum ThermalMode  { Performance, Balanced /*défaut*/, Quiet, Auto }   // profil : app.thermal_mode
enum ThermalLevel { Nominal, Fair, Serious, Critical, Unknown }
enum PowerSource  { Ac, Battery, Unknown }
struct SystemSample { thermal: ThermalLevel, cpu_load: Option<f32> /*0–100*/, power: PowerSource,
                      battery_percent: Option<f32>, logical_cores: Option<u32> }
enum Regime { Full, Reduced, Minimal, Paused }            // ordonné
struct LocalHints { num_thread: Option<u32>, num_ctx: Option<u32> }   // Default = None/None
struct Throttle { max_concurrent_jobs: u8, local_llm_paused: bool, local: LocalHints, cooldown_ms: u64 }
struct ThermalStatus { mode, regime, throttle, sample: Option<SystemSample>,
                       cpu_load_smoothed: Option<f32>, reason: String, fan_speed_readable: bool /*toujours false*/ }
```

## Régimes → bridage

| Régime | jobs | LLM local | `num_thread` Ollama | `num_ctx` | pause entre jobs |
|---|---|---|---|---|---|
| `Full` | 1 | actif | défaut Ollama | défaut | 0 |
| `Reduced` | 1 | actif | max(2, cœurs/2) | 4096 | 2 s |
| `Minimal` | 1 | actif | max(1, cœurs/4) | 2048 | 10 s |
| `Paused` | 0 | **en pause** | max(1, cœurs/4) | 2048 | 30 s |

`max_concurrent_jobs` : le moteur n'exécute qu'**un** job à la fois (pas de parallélisme) ;
`0` = le worker ne démarre plus de job. Les appels API distants ne chauffent pas la
machine mais `Paused` arrête tout (OCR, conversions, etc. chauffent aussi).

## Cible par mode

Le CPU est en partie **auto-induit** (Ollama lui-même) : le CPU seul ne peut jamais
mettre en pause, sinon boucle pause → refroidit → reprise → chauffe. Seul l'état
thermique de l'OS peut mener à `Paused`.

| Mode | Nominal / Unknown | Fair | Serious | Critical | CPU lissé (bascule de Schmitt) |
|---|---|---|---|---|---|
| Performance | Full | Full | Full | **Paused** | ignoré |
| Balanced | Full | Full | Minimal | Paused | ≥ 85 % → au moins Reduced (relâché < 65 %) |
| Quiet | Reduced (plancher) | Minimal | Paused | Paused | ≥ 60 % → au moins Minimal (relâché < 40 %) |
| Auto | secteur : Balanced ; batterie : Quiet ; batterie ≤ 20 % : Paused |

Lissage CPU : moyenne mobile exponentielle, α = 0,3 par échantillon.

## Hystérésis et délai minimal (anti-oscillation)

* **Montée immédiate** : si la cible est plus sévère que le régime courant, on y passe
  au premier échantillon.
* **Descente lente** : la cible plus douce doit tenir **en continu** `CALM_MS = 60 s`
  ET le régime courant doit avoir duré `MIN_DWELL_MS = 120 s` ; on descend alors
  d'**un seul cran**, ce qui relance les deux délais.
* Les seuils CPU ont un écart de 20 points entre armement et relâchement.
* **Changement de mode** par l'utilisateur : appliqué immédiatement dans les deux sens.
* Échantillonnage : toutes les 5 s sur secteur, 15 s sur batterie.

## Intégration moteur (`vk-engine/src/thermal.rs`)

* `Engine` porte un `Arc<Thermal>` (gouverneur + sonde derrière des `Mutex`). Par défaut
  la sonde est `NullProbe` (tout `Unknown`) : **aucun test ne dépend de la machine**.
* `Engine::spawn_thermal(probe)` (appelé par l'app et `vk daemon`, pas par `spawn_daemon`)
  lance le fil d'échantillonnage ; `Engine::thermal_tick_at(now_ms)` fait un pas (tests :
  `SimulatedProbe` + horloge injectée).
* Pause **thermique** du LLM local : en mémoire, jamais persistée, distincte de la pause
  utilisateur ; fusionnée dans `paused_providers()` (fournisseurs `kind = local`). L'appel en
  cours se termine, le suivant attend. Jamais de bascule silencieuse vers le cloud. À la
  reprise, les jobs `Paused` sont remis en file.
* Ollama reçoit `LlmRequest.local` (`num_thread`, `num_ctx`) ajoutés à `options` si présents.
* Le worker du daemon applique `cooldown_ms` après chaque **pas** de traitement (un job à plusieurs
  étapes attend donc plusieurs fois : bridage volontairement plus fort) et ne démarre aucun job si
  `max_concurrent_jobs = 0`.
* Porte thermique : les étapes LLM (Route, Classify, Distill) refusent d'entrer tant que le LLM local
  est en pause thermique (`VkError::Paused`), même sans routage explicite, pour qu'aucune politique
  (`LocalFirst`…) ne bascule vers le cloud pendant la pause.
* Limite connue : à la reprise thermique, tous les jobs `Paused` sont remis en file ; ceux qu'une pause
  utilisateur retient y retournent aussitôt (bruit d'événements, pas d'effet sur le résultat).
* `Event::SystemChanged { status }` : émis seulement si le régime ou le mode change.
* API : `thermal_status()`, `set_thermal_mode(mode)` (persiste `app.thermal_mode`).
* IPC : `thermal_status`, `set_thermal_mode`.

## Recette manuelle (tray, Lot E2)

À faire à la main (l'app Tauri n'est pas testée par la CI). Logique couverte par `cargo test -p vk-engine tray`.

**macOS**
1. Au repos, la barre de menus affiche `⟡` (sans nombre).
2. Déposer 3 fichiers : le titre passe à `⟡ 3` (puis décroît) et le glyphe alterne discrètement (⟡ ◇ ⟡ ◆, ~0,7 s) tant que des jobs tournent ; l'animation s'arrête à `⟡` au repos.
3. Le menu liste les jobs en cours avec leur étape (5 max, puis « … et N autres »), les tokens du jour (ex. `12,3 k`) et le dernier résultat (terminé / à revoir / échec + titre).
4. Sous-menu « Thermique » : choisir Silencieux ; la coche suit et `vk thermal` affiche le mode `quiet`. Refaire avec Performance, Équilibré, Auto. Le régime actuel est affiché (désactivé) dans le sous-menu.
5. Pause globale : cocher ; un nouveau job s'arrête après masquage (`vk status`), la case reste cochée. Décocher : reprise.
6. Pause par fournisseur : cocher un fournisseur ; il n'est plus choisi (`vk status`) ; la raccourci ⌘⇧P reste synchronisé avec la case « Pause globale ».
7. État thermique réel : lancer une charge CPU (ex. `yes > /dev/null` ×N) en mode Silencieux et vérifier avec `vk thermal` que le régime monte (Reduced puis Minimal) et que le menu l'indique après quelques secondes.
8. Mode Auto, débrancher le secteur : le régime passe à Reduced (batterie → Quiet) ; rebrancher : retour progressif (délais d'hystérésis de ce document).
9. Aucune activité CPU au repos : le fil du tray reste bloqué (pas de rafraîchissement sans événement).

**Windows / Linux**
1. Pas de titre dans la zone de notification : survoler l'icône affiche l'info-bulle (jobs actifs, tokens du jour, mode et régime, pause globale, dernier résultat).
2. Le menu contient les mêmes entrées ; vérifier modes, pauses et Quitter. Linux : certains environnements (GNOME sans extension AppIndicator) n'affichent pas le tray.
