// Helpers purs de l'écran Historique.
import type { FileChangeKind, HistoryEntry, UndoReport } from "../../ipc/api";

export const KIND_LABEL: Record<FileChangeKind, string> = {
  created: "créé",
  modified: "modifié",
  moved: "déplacé",
};

/** Libellé court du nombre de fichiers : « 2 fichiers (1 annulé) ». */
export function filesSummary(e: Pick<HistoryEntry, "files">): string {
  const n = e.files.length;
  if (n === 0) return "aucun fichier";
  const rev = e.files.filter((f) => f.reverted).length;
  const base = `${n} fichier${n > 1 ? "s" : ""}`;
  return rev > 0 ? `${base} (${rev} annulé${rev > 1 ? "s" : ""})` : base;
}

/** Date locale lisible ; renvoie la chaîne brute si elle n'est pas analysable. */
export function fmtDate(iso: string): string {
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? iso : d.toLocaleString("fr-FR", { dateStyle: "short", timeStyle: "short" });
}

/** Le bouton « Ouvrir dans Obsidian » n'a de sens que pour une note encore présente. */
export function canOpen(f: { reverted: boolean }): boolean {
  return !f.reverted;
}

/** Résumé exploitable d'un `UndoReport` (VK-10) : ne masque jamais conflits ni erreurs. */
export function undoFeedback(r: UndoReport): { text: string; level: "ok" | "warn" | "error" } {
  const parts: string[] = [`${r.reverted} écriture(s) annulée(s)`];
  if (r.conflicts.length > 0) {
    parts.push(`${r.conflicts.length} conflit(s) non annulé(s) : ${r.conflicts.join(", ")}`);
  }
  if (r.errors.length > 0) {
    parts.push(`${r.errors.length} erreur(s) : ${r.errors.join(" ; ")}`);
  }
  const level: "ok" | "warn" | "error" = r.errors.length > 0 ? "error" : r.conflicts.length > 0 ? "warn" : "ok";
  return { text: parts.join(" · "), level };
}
