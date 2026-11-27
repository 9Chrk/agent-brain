// Bus d'effets : n'importe quel écran déclenche une réaction du fond, sans dépendre du Worker.
import type { RippleKind } from "./fx";

export type FxEvent = { kind: RippleKind; x: number; y: number } | { kind: "sweep" };

const NAME = "vk-fx";

/** Onde (clic, dépôt, éclosion « diamant », erreur) ; centre de la fenêtre par défaut. */
export function fxRipple(kind: RippleKind, x?: number, y?: number) {
  const detail: FxEvent = { kind, x: x ?? window.innerWidth / 2, y: y ?? window.innerHeight / 2 };
  window.dispatchEvent(new CustomEvent<FxEvent>(NAME, { detail }));
}

/** Balayage horizontal (changement d'écran). */
export function fxSweep() {
  window.dispatchEvent(new CustomEvent<FxEvent>(NAME, { detail: { kind: "sweep" } }));
}

export function onFx(f: (e: FxEvent) => void): () => void {
  const h = (e: Event) => f((e as CustomEvent<FxEvent>).detail);
  window.addEventListener(NAME, h);
  return () => window.removeEventListener(NAME, h);
}
