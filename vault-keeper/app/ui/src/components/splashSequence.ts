// Séquence de l'écran de démarrage : logique PURE (étapes réelles, rythme de la taille, journal).

export interface BootInput {
  core: boolean; // pont IPC joint
  vaults: number | null; // profil lu (nombre de coffres)
  ready: boolean; // première synchro faite (file + fournisseurs)
  pendingJobs: number;
  providers: number; // fournisseurs actifs
}

export interface BootStep {
  key: string;
  label: string;
  done: boolean;
  info: string;
}

const plural = (n: number, one: string, many: string) => `${n} ${n > 1 ? many : one}`;

/** Les vraies étapes du démarrage, dans l'ordre, dérivées de l'état du store. */
export function bootSteps(s: BootInput): BootStep[] {
  return [
    { key: "core", label: "cœur joint", done: s.core, info: "" },
    { key: "profile", label: "profil lu", done: s.vaults !== null, info: s.vaults !== null ? plural(s.vaults, "coffre", "coffres") : "" },
    { key: "queue", label: "file chargée", done: s.ready, info: s.ready ? `${s.pendingJobs} en attente` : "" },
    { key: "providers", label: "fournisseurs", done: s.ready, info: s.ready ? plural(s.providers, "actif", "actifs") : "" },
  ];
}

/** Durée naturelle de la taille quand le démarrage traîne (s). */
export const CARVE_SECONDS = 0.55;
/** Une fois tout prêt, le reste de la taille est joué en au plus ce temps (s). */
export const FINISH_SECONDS = 0.25;

/**
 * Avance la progression `p` de la taille de `dt` secondes.
 * - Jamais en avance sur le démarrage réel : plafonnée par la part d'étapes finies.
 * - Aucune attente artificielle : dès que tout est prêt, le reste est accéléré
 *   pour finir en ≤ `FINISH_SECONDS`.
 */
export function advanceCarve(p: number, dt: number, doneRatio: number, allDone: boolean): number {
  const cap = allDone ? 1 : 0.2 + 0.65 * doneRatio;
  const base = 1 / CARVE_SECONDS;
  const rate = allDone ? Math.max(base, 1 / FINISH_SECONDS) : base;
  // `p` déjà au-delà du plafond (impossible en pratique) : on ne recule jamais
  return Math.max(p, Math.min(cap, p + rate * Math.max(0, dt)));
}

/** Horodatage mono du journal : `+0042ms`, `+1.20s` au-delà d'une seconde. */
export function stamp(ms: number): string {
  const v = Math.max(0, Math.round(ms));
  return v < 1000 ? `+${String(v).padStart(4, "0")}ms` : `+${(v / 1000).toFixed(2)}s`;
}

/** Garde-fou : l'app n'est jamais bloquée derrière l'écran plus longtemps (ms). */
export const SPLASH_GUARD_MS = 8000;
/** Au-delà, l'étape en cours est signalée comme lente (ms). */
export const SLOW_MS = 2500;
