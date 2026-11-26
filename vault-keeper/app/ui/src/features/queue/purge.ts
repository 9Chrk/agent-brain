import type { PurgeReport } from "../../ipc/generated/PurgeReport";

/** Un job déjà purgé n'est plus purgeable (état annulé + last_error « purgé… »). */
export function isPurged(job: { state: string; last_error: string | null }): boolean {
  return job.state === "cancelled" && (job.last_error ?? "").startsWith("purgé");
}

/** Message de toast résumant une purge. */
export function purgeMessage(r: PurgeReport): string {
  let m = `Purgé : ${r.reverted} écriture(s) annulée(s), archive ${r.archive_removed ? "supprimée" : "conservée"}`;
  if (r.archive_note) m += ` (${r.archive_note})`;
  if (r.kept.length) m += ` — conservée(s) car modifiée(s) : ${r.kept.join(", ")}`;
  return m;
}
