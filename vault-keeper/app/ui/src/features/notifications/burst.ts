// Regroupement des toasts en rafale (§3.5). Fonctions pures, horloge injectée.
import { isOpenFailure, type MaybeAcked } from "./group";

export const BURST_WINDOW_MS = 2000;
export const MAX_TOASTS = 3;
export const TOAST_TTL_MS = 5000;

/** Ce qu'il faut savoir d'une notification entrante pour la mettre en toast (un `Notice` convient). */
export interface Incoming {
  id: string;
  key: string;
  title: string;
  fileName?: string;
}

export interface Toast {
  id: string;
  kind: "burst" | "overflow";
  /** Signature (vide pour le débordement). */
  key: string;
  title: string;
  /** Nombre de notifications regroupées. */
  count: number;
  /** Jusqu'à 2 noms de fichiers. */
  files: string[];
  /** Dernière mise à jour (ms) : base de la fenêtre et de l'expiration. */
  at: number;
}

const OVERFLOW_ID = "toast-overflow";

/** Un job vient-il d'échouer (→ toast) ? Faux si déjà `failed`, état précédent inconnu ou acquitté. */
export function isNewFailure(prev: MaybeAcked | undefined, next: MaybeAcked): boolean {
  return prev !== undefined && prev.state !== "failed" && next.state === "failed" && isOpenFailure(next);
}

/**
 * Ajoute des notifications entrantes aux toasts visibles. Même signature à moins de
 * `windowMs` d'un toast → compte incrémenté ; sinon nouveau toast. Au-delà de `max`,
 * le dernier devient « + N autres notifications ». Ne mute pas `toasts`.
 */
export function coalesce(
  toasts: readonly Toast[],
  incoming: readonly Incoming[],
  now: number,
  windowMs = BURST_WINDOW_MS,
  max = MAX_TOASTS,
): Toast[] {
  const out = toasts.map((t) => ({ ...t, files: t.files.slice() }));
  for (const inc of incoming) {
    const hit = out.find((t) => t.kind === "burst" && t.key === inc.key && now - t.at < windowMs);
    if (hit) {
      hit.count++;
      hit.at = now;
      if (inc.fileName && hit.files.length < 2 && !hit.files.includes(inc.fileName)) hit.files.push(inc.fileName);
      continue;
    }
    const ov = out.find((t) => t.kind === "overflow");
    if (ov) { ov.count++; ov.at = now; continue; }
    if (out.length >= max) {
      const last = out.pop() as Toast;
      out.push({ id: OVERFLOW_ID, kind: "overflow", key: "", title: "", count: last.count + 1, files: [], at: now });
    } else {
      out.push({ id: `toast-${inc.key}-${now}-${inc.id}`, kind: "burst", key: inc.key, title: inc.title,
        count: 1, files: inc.fileName ? [inc.fileName] : [], at: now });
    }
  }
  return out;
}

/** Retire les toasts expirés (`ttlMs` après leur dernière mise à jour). */
export function pruneToasts(toasts: readonly Toast[], now: number, ttlMs = TOAST_TTL_MS): Toast[] {
  return toasts.filter((t) => now - t.at < ttlMs);
}

/** Retire un toast (bouton ×). */
export function dropToast(toasts: readonly Toast[], id: string): Toast[] {
  return toasts.filter((t) => t.id !== id);
}

/** « 12 échecs · OCR impossible » / « Échec · OCR impossible » / « + 9 autres notifications ». */
export function toastTitle(t: Toast): string {
  if (t.kind === "overflow") return `+ ${t.count} autres notifications`;
  return t.count > 1 ? `${t.count} échecs · ${t.title}` : `Échec · ${t.title}`;
}

/** « Cours12.pdf, Cours3 (6).pdf, +10 » (vide pour le débordement). */
export function toastDetail(t: Toast): string {
  if (t.kind === "overflow" || t.files.length === 0) return "";
  const more = t.count - t.files.length;
  return more > 0 ? `${t.files.join(", ")}, +${more}` : t.files.join(", ");
}
