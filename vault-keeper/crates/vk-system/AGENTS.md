# vk-system — sondes système en lecture seule

**Rôle** : lire l'état de la machine (thermique de l'OS, charge CPU, secteur/batterie) et en déduire un **régime** (`Full` / `Reduced` / `Minimal` / `Paused`) selon le mode du profil (`app.thermal_mode` : performance / balanced / quiet / auto). Conception et seuils : [`docs/architecture/thermal.md`](../../docs/architecture/thermal.md).

**API** : `SystemProbe` (`OsProbe`, `NullProbe`, `SimulatedProbe`), `Governor::{new, observe, set_mode, regime, throttle, status}`, `throttle_for(regime, cores)`, constantes `MIN_DWELL_MS`, `CALM_MS`, `SAMPLE_PERIOD_*_MS`, `EMA_ALPHA`. Types partagés avec l'UI : `vk_types::system`.

**Invariants**
- **Lecture seule** : aucune écriture, aucun réseau, aucun sous-process (`pmset` interdit), aucun `unsafe` (APIs sûres de `objc2-foundation`, `starship-battery`, `sysinfo`). Seul crate autorisé à importer ces dépendances (`deny.toml`, `scripts/check-boundaries.sh`).
- **Jamais bloquant ni en erreur** : ce qui ne se lit pas vaut `Unknown` / `None` et le gouverneur l'ignore.
- **Gouverneur pur et déterministe** (horloge injectée en ms) : montée immédiate ; descente d'un cran seulement après `CALM_MS` de calme continu **et** `MIN_DWELL_MS` dans le régime ; le CPU seul ne met jamais en pause (charge auto-induite par le LLM local).
- **Limite assumée** : la vitesse des ventilateurs n'est pas lisible sans droits admin (Apple Silicon) ; `ThermalStatus.fan_speed_readable` vaut toujours `false`.

**Étendre** : nouvel OS → `src/os/<os>.rs` + branche `cfg` dans `os/mod.rs` ; nouveau seuil → `governor.rs` + cas dans `tests.rs` (tableau mode × niveau, anti-oscillation).

**Tests** : `cargo test -p vk-system` — sonde simulée uniquement (aucune dépendance à la machine), faux sysfs dans un répertoire temporaire.
