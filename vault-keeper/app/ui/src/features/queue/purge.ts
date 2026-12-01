import type { PurgeReport } from "../../ipc/generated/PurgeReport";

/** Un job déjà purgé complètement n'est plus purgeable (état annulé + last_error « purgé » ou « purgé (…) »). */
export function isPurged(job: { state: string; last_error: string | null }): boolean {
  if (job.state !== "cancelled") return false;
  const err = job.last_error ?? "";
  return err === "purgé" || err.startsWith("purgé (");
}

/** Une purge en cours ou partielle reste visible et relançable. */
export function isPurgePartial(job: { state: string; last_error: string | null }): boolean {
  if (job.state !== "cancelled") return false;
  const err = job.last_error ?? "";
  return err.startsWith("purge en cours") || err.startsWith("purge partielle");
}

/** Message de toast résumant une purge. */
export function purgeMessage(r: PurgeReport): string {
  let m = `Purgé : ${r.reverted} écriture(s) annulée(s), archive ${r.archive_removed ? "supprimée" : "conservée"}`;
  if (r.archive_note) m += ` (${r.archive_note})`;
  if (r.kept.length) m += ` — conservée(s) car modifiée(s) : ${r.kept.join(", ")}`;
  return m;
}
