import type { Job } from "../../ipc/api";

/** Chemins saisis un par ligne : espaces et guillemets de copier-coller retirés, doublons ignorés. */
export function splitPaths(raw: string): string[] {
  const out: string[] = [];
  for (const line of raw.split(/\r?\n/)) {
    const p = line.trim().replace(/^(['"])(.*)\1$/, "$2").trim();
    if (p && !out.includes(p)) out.push(p);
  }
  return out;
}

/** Derniers jobs venus d'un dépôt (glisser-déposer ou texte collé), du plus récent au plus ancien. */
export function recentDrops(jobs: Job[], limit = 12): Job[] {
  return jobs
    .filter((j) => j.source.origin.kind === "drop")
    .slice()
    .sort((a, b) => b.created_at.localeCompare(a.created_at))
    .slice(0, limit);
}
