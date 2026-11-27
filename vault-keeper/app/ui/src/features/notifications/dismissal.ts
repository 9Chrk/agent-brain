// Effacement optimiste + annulation, relance de masse, réconciliation (§3.4, §5.4). Pur.
import type { Notice } from "./group";

export const UNDO_MS = 6000;
export const RETRY_CONCURRENCY = 8;
export const LOAD_CAP = 2000;

export interface DismissResult {
  /** Notifications restantes (même ordre). */
  kept: Notice[];
  /** Notifications retirées (pour l'annulation). */
  removed: Notice[];
}

/** Retire localement les notifications `ids` (O(n)). */
export function applyDismiss(notices: readonly Notice[], ids: readonly string[]): DismissResult {
  const set = new Set(ids);
  const kept: Notice[] = [];
  const removed: Notice[] = [];
  for (const n of notices) (set.has(n.id) ? removed : kept).push(n);
  return { kept, removed };
}

/** Réinsère les notifications retirées, sans doublon, triées par date décroissante. */
export function undoDismiss(notices: readonly Notice[], removed: readonly Notice[]): Notice[] {
  const have = new Set(notices.map((n) => n.id));
  const back = removed.filter((n) => !have.has(n.id));
  if (!back.length) return notices.slice();
  return [...notices, ...back].sort((a, b) => b.at - a.at);
}

/** « 204 notifications effacées » (le bouton « Annuler » est à part). */
export function dismissMessage(n: number): string {
  return n === 1 ? "1 notification effacée" : `${n} notifications effacées`;
}

/** « 204 relances lancées » / « 200 relancées · 4 refusées ». */
export function retryMessage(ok: number, ko: number): string {
  if (ko === 0) return ok === 1 ? "1 relance lancée" : `${ok} relances lancées`;
  return `${ok} ${ok > 1 ? "relancées" : "relancée"} · ${ko} ${ko > 1 ? "refusées" : "refusée"}`;
}

/** « Impossible d'effacer : … » / « Impossible de relancer : … ». */
export function ipcErrorMessage(verb: "effacer" | "relancer", reason: unknown): string {
  const r = reason instanceof Error ? reason.message : String(reason);
  return `Impossible ${verb === "effacer" ? "d'effacer" : "de relancer"} : ${r}`;
}

/** Faut-il recharger en silence ? (compteur serveur ≠ liste locale, hors liste tronquée). */
export function needsReload(failedOpen: number, loaded: number, cap = LOAD_CAP): boolean {
  return failedOpen !== loaded && failedOpen < cap;
}

export type Settled<T, R> = { ok: true; value: R; item: T } | { ok: false; error: unknown; item: T };

/** Exécute `fn` sur chaque élément avec au plus `limit` appels simultanés ; ne rejette jamais. */
export async function mapLimit<T, R>(
  items: readonly T[],
  limit: number,
  fn: (item: T) => Promise<R>,
): Promise<Array<Settled<T, R>>> {
  const out = new Array<Settled<T, R>>(items.length);
  let next = 0;
  const worker = async () => {
    for (let i = next++; i < items.length; i = next++) {
      try { out[i] = { ok: true, value: await fn(items[i]), item: items[i] }; }
      catch (error) { out[i] = { ok: false, error, item: items[i] }; }
    }
  };
  await Promise.all(Array.from({ length: Math.min(limit, items.length) }, worker));
  return out;
}
