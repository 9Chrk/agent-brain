// Scénarios du backend de démo. Choisis par le paramètre d'URL `?scenario=` :
//
//   normal  (défaut) 3 coffres (etude, perso, travail), ~300 notes, ~1350 tâches dans tous les états
//                    (≈ 900 en attente pour ≈ 15 M de tokens, ~90 en cours, ~200 en échec, des revues avec diffs),
//                    historique, usage/coûts, audit réseau, dossiers suivis, fournisseurs variés.
//   empty            Tout vide : 3 coffres sans note, aucune tâche, aucun historique, aucun usage.
//                    Variante `&vaults=0` : aucun coffre du tout (déclenche l'onboarding).
//   long             Textes très longs : noms de fichiers de 120 caractères, chemins profonds,
//                    erreurs de 2000 caractères, titres de notes et descriptions interminables.
//   many             Beaucoup d'éléments : 3000 notes, 1500 tâches, 500 entrées d'historique.
//   avalanche        Même base que `normal` (3 coffres, ~300 notes, ≈ 900 en attente, ~90 en cours, ~210 en échec),
//                    mais `listJobs` renvoie EN TÊTE (les plus récents) une rafale d'au moins 12 échecs consécutifs
//                    (Cours1.pdf … Cours15.pdf, TP8.pdf, Séance_4_tp_3.pdf) avec les messages réels longs
//                    (tesseract/Leptonica, « PDF illisible… »), donc les 8 premières lignes du fil Activité de
//                    l'Accueil sont toutes des échecs. Le moteur est en pause globale (« En pause — l'IA attend,
//                    la conversion continue. », bouton « Reprendre ») ; le timer (~2 s) continue d'émettre de
//                    nouveaux échecs (job_updated → failed + journal d'erreur « Échec : … »), y compris en pause,
//                    et ils restent les plus récents de `listJobs`.
//   errors           Le backend rejette plusieurs méthodes, fournisseurs injoignables,
//                    coffre introuvable, thermique critique, journal réseau plein de refus.
//
// Tout est déterministe (PRNG à graine fixe) ; seuls les horodatages dépendent de l'heure de chargement.
import type { JobState } from "../generated/JobState";

export type ScenarioId = "normal" | "empty" | "long" | "many" | "errors" | "avalanche";

export interface ScenarioSpec {
  id: ScenarioId;
  /** Nombre total de notes (réparties entre les coffres). */
  notes: number;
  /** Nombre de tâches par état. */
  jobs: Record<JobState, number>;
  /** Textes démesurés (noms, chemins, erreurs, titres). */
  long: boolean;
  /** Le backend échoue sur plusieurs méthodes. */
  errors: boolean;
  /** Aucun contenu (coffres vides, rien dans la file). */
  empty: boolean;
  /** Nombre d'enregistrements d'usage générés. */
  usage: number;
  /** Nombre de lignes d'audit réseau. */
  egress: number;
  /** Émet des événements de progression périodiques. */
  live: boolean;
  /** Rafale d'échecs récents en tête de `listJobs`, échecs émis en continu, moteur en pause globale. */
  burst: boolean;
}

const none: Record<JobState, number> = { queued: 0, running: 0, paused: 0, waiting_budget: 0, needs_review: 0, applied: 0, failed: 0, cancelled: 0, skipped: 0 };

const normalJobs: Record<JobState, number> = { queued: 900, running: 90, paused: 4, waiting_budget: 12, needs_review: 24, applied: 80, failed: 200, cancelled: 6, skipped: 40 };

export const SCENARIOS: Record<ScenarioId, ScenarioSpec> = {
  normal: { id: "normal", notes: 300, jobs: normalJobs, long: false, errors: false, empty: false, usage: 600, egress: 400, live: true, burst: false },
  empty: { id: "empty", notes: 0, jobs: none, long: false, errors: false, empty: true, usage: 0, egress: 0, live: false, burst: false },
  long: { id: "long", notes: 300, jobs: { ...normalJobs, queued: 120, running: 12, failed: 40, applied: 30, skipped: 10 }, long: true, errors: false, empty: false, usage: 120, egress: 80, live: true, burst: false },
  many: { id: "many", notes: 3000, jobs: { queued: 700, running: 90, paused: 6, waiting_budget: 14, needs_review: 40, applied: 500, failed: 90, cancelled: 20, skipped: 40 }, long: false, errors: false, empty: false, usage: 1500, egress: 500, live: true, burst: false },
  errors: { id: "errors", notes: 300, jobs: { ...normalJobs, running: 8, queued: 300, failed: 260, applied: 20 }, long: false, errors: true, empty: false, usage: 200, egress: 300, live: true, burst: false },
  avalanche: { id: "avalanche", notes: 300, jobs: { ...normalJobs, failed: 210 }, long: false, errors: false, empty: false, usage: 600, egress: 400, live: true, burst: true },
};

export interface ScenarioChoice {
  id: ScenarioId;
  /** `?vaults=0` : aucun coffre (premier lancement). */
  noVaults: boolean;
}

/** Lit `?scenario=` (et `&vaults=0`) ; valeur inconnue ou absente = `normal`. */
export function scenarioFromSearch(search: string): ScenarioChoice {
  const q = new URLSearchParams(search);
  const raw = q.get("scenario") ?? "normal";
  const id = (raw in SCENARIOS ? raw : "normal") as ScenarioId;
  return { id, noVaults: id === "empty" && q.get("vaults") === "0" };
}
