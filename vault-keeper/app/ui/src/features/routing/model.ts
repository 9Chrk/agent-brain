// Libellés purs de l'Aiguillage (testés).
import type { LlmRouteJson, RouteDecision } from "../../ipc/api";

export function describeDecision(d: RouteDecision): { title: string; detail: string; tone: "" | "warn" | "muted" } {
  switch (d.decision) {
    case "route":
      return { title: `${d.vault} / ${d.folder}`, detail: `règle « ${d.rule} »${d.note_type ? ` · type ${d.note_type}` : ""}`, tone: "" };
    case "inbox":
      return { title: `${d.vault} / Inbox`, detail: d.reason, tone: "warn" };
    case "skip":
      return { title: "ignoré", detail: d.reason, tone: "muted" };
    case "archive_only":
      return { title: "archivé seulement", detail: d.vault, tone: "muted" };
    case "needs_llm":
      return { title: d.vault, detail: "aucune règle : le modèle choisira le dossier", tone: "" };
  }
}

const list = (v: string | string[] | undefined) => (v === undefined ? null : Array.isArray(v) ? v.join(" | ") : v);

/** « cours · fr · code » ; « tout » si aucune condition. */
export function describeWhen(w: LlmRouteJson["when"]): string {
  const parts = [list(w.kind), list(w.lang), list(w.sensitivity), list(w.length), w.has_code === undefined ? null : w.has_code ? "code" : "sans code", w.has_math === undefined ? null : w.has_math ? "maths" : "sans maths"].filter(Boolean);
  return parts.length ? parts.join(" · ") : "tout";
}
