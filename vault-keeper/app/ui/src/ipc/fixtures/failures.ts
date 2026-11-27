// Fixture de dev : avalanche d'échecs pour le backend simulé (mock.ts).
// Activée par `?pannes=<n>` dans l'URL. Déterministe : aucun Math.random.
import type { Job } from "../generated/Job";
import type { Stage } from "../generated/Stage";

const MAX_PANNES = 5000;
const COURS_DIR = "/Users/Jawad/Documents/ULB - BA2/F114 Q2";
const VAULTS = ["etude", "perso", "travail"];
const STAGES: Stage[] = ["detect", "convert", "classify", "distill", "plan", "review"];
const OCR_ERROR = (path: string) =>
  `tesseract : Error in pixReadStream: Pdf reading is not supported\nLeptonica Error in pixRead: pix not read: ${path}\nError during processing.`;

/** Nombre de pannes demandé par `?pannes=<n>` (absent ou invalide : 0, borné à 5000). */
export function failureCount(search: string): number {
  const raw = new URLSearchParams(search).get("pannes");
  if (raw === null || !/^\d+$/.test(raw)) return 0;
  return Math.min(Number(raw), MAX_PANNES);
}

/** Erreur du pipeline pour l'index i (répartition fixe en centièmes). */
function errorFor(i: number, name: string): string {
  const bucket = i % 100;
  if (bucket < 85) return OCR_ERROR(`${COURS_DIR}/${name}`);
  if (bucket < 89) return "lopdf : Xref(Start) — invalid start value";
  if (bucket < 92) return "tag non autorisé : « machine learning » (espaces interdits)";
  if (bucket < 95) return "anthropic : délai dépassé après 120 s (POST /v1/messages)";
  if (bucket < 97) return "coffre introuvable : /Users/Jawad/Obsidian/travail";
  if (bucket < 99) return `fichier introuvable : /Users/Jawad/Downloads/scan-${(i % 40) + 1}.jpg`;
  return "budget mensuel dépassé pour openai (25,00 $)";
}

/** Nom de fichier pour l'index i (cours PDF la plupart du temps). */
function nameFor(i: number): string {
  const k = (i % 40) + 1;
  if (i % 100 < 85) return [`Cours${k}.pdf`, `TP${k}.pdf`, `Séance_${k}_tp.pdf`][i % 3];
  return [`notes-${k}.md`, `polycopie-${k}.pdf`, `resume-${k}.md`][i % 3];
}

function build(id: string, i: number, hexPad: string, name: string, lastError: string, now: number): Job {
  const updated = now - (i + 1) * 53_000;
  const created = updated - (120_000 + (i % 5) * 60_000);
  const fromDrop = i % 4 === 0;
  const path = fromDrop ? `/Users/Jawad/Downloads/${name}` : `${COURS_DIR}/${name}`;
  return {
    id,
    kind: "ingest",
    source: {
      origin: fromDrop ? { kind: "drop" } : { kind: "watcher", id: "ulb" },
      path,
      name,
      sha256: (i + 1).toString(16).padStart(64, hexPad),
    },
    state: "failed",
    stage: STAGES[i % STAGES.length],
    attempts: (i % 4) + 1,
    priority: 0,
    est_tokens: 1500 + (i % 7) * 300,
    vault: VAULTS[i % VAULTS.length],
    pipeline: "ingest-default",
    last_error: lastError,
    created_at: new Date(created).toISOString(),
    updated_at: new Date(updated).toISOString(),
    acked_at: null,
  };
}

/** n jobs `failed` (ids `fail-<i>`), le plus récent en premier. */
export function makeFailedJobs(n: number, now = Date.now()): Job[] {
  return Array.from({ length: n }, (_, i) => {
    const name = nameFor(i);
    return build(`fail-${i}`, i, "0", name, errorFor(i, name), now);
  });
}

/** Échec OCR « en direct » (rafale) d'id `fail-live-<n>`. */
export function makeLiveOcrFailure(n: number, now = Date.now()): Job {
  const name = `Cours${n}.pdf`;
  return build(`fail-live-${n}`, n, "f", name, OCR_ERROR(`${COURS_DIR}/${name}`), now);
}
