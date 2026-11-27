// Fil d'activité de l'Accueil, dessiné dans le langage du cortex (nœuds, arêtes, pointillés).
// Logique PURE et testée : ton d'un job (couleur du nœud) et progression (points allumés).
import type { Job, JobState } from "../../ipc/api";

/** Ton d'un nœud d'activité : vivant (violet qui pulse), à toi (violet fixe), budget (ambre), erreur (rouge), fini / calme (neutre). */
export type Tone = "live" | "await" | "warn" | "fail" | "done" | "idle";

const TONE: Record<JobState, Tone> = {
  queued: "live",
  running: "live",
  paused: "idle",
  waiting_budget: "warn",
  needs_review: "await",
  applied: "done",
  failed: "fail",
  cancelled: "idle",
  skipped: "idle",
};

export const toneOf = (state: JobState): Tone => TONE[state];

/** Étapes du pipeline, dans l'ordre (miroir de `Stage` côté Rust). */
export const STAGES = ["detect", "convert", "archive", "redact", "classify", "route", "distill", "plan", "review", "apply", "garden"] as const;

/** Nombre de points d'une barre de progression pointilliste. */
export const DOTS = 22;

/**
 * Points allumés pour un job : un job appliqué est plein, un job ignoré ou annulé reste à son étape,
 * un job inconnu (étape hors liste) n'allume rien. Toujours entre 0 et DOTS.
 */
export function litDots(job: Pick<Job, "stage" | "state">, dots = DOTS): number {
  if (job.state === "applied") return dots;
  const i = STAGES.indexOf(job.stage as (typeof STAGES)[number]);
  if (i < 0) return 0;
  return Math.max(1, Math.min(dots, Math.round(((i + 1) / STAGES.length) * dots)));
}

/** Les jobs vivants d'abord, puis ceux qui t'attendent, puis le reste (ordre d'arrivée conservé à égalité). */
export function activityOrder<J extends Pick<Job, "state">>(jobs: readonly J[]): J[] {
  const rank: Record<Tone, number> = { live: 0, await: 1, warn: 2, fail: 3, done: 4, idle: 5 };
  return jobs
    .map((j, i) => ({ j, i }))
    .sort((a, b) => rank[toneOf(a.j.state)] - rank[toneOf(b.j.state)] || a.i - b.i)
    .map((x) => x.j);
}

/** États du « travail en cours » du fil Activité (les échecs vont dans le centre de notifications). */
const IN_PROGRESS: ReadonlySet<JobState> = new Set<JobState>(["queued", "running", "needs_review", "waiting_budget"]);
export const isInProgress = (state: JobState): boolean => IN_PROGRESS.has(state);
