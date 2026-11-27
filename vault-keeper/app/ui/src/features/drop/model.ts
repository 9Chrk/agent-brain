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

/** Âge relatif court en français (« à l'instant », « il y a 5 min », « il y a 3 h », « il y a 2 j »). */
export function timeAgo(iso: string, now = Date.now()): string {
  const t = new Date(iso).getTime();
  if (!Number.isFinite(t)) return "";
  const m = Math.max(0, Math.floor((now - t) / 60_000));
  if (m < 1) return "à l'instant";
  if (m < 60) return `il y a ${m} min`;
  if (m < 60 * 48) return `il y a ${Math.floor(m / 60)} h`;
  return `il y a ${Math.floor(m / 1440)} j`;
}
