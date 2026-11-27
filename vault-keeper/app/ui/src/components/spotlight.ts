// Lueur qui suit le pointeur sur le filet des surfaces (cartes, panneaux, résultats).
// Un seul écouteur pour toute l'app : il pose --mx / --my sur la surface survolée, le CSS dessine
// la lueur (blanche, jamais colorée : le violet reste au cortex et au fond ASCII).
// Coupé si « réduire les animations ».

export const SPOTLIT = ".panel, .card, .hit, .vk-card";

export function installSpotlight(doc: Document = document): () => void {
  const reduced = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
  if (reduced) return () => {};
  const onMove = (e: MouseEvent) => {
    const el = (e.target as Element | null)?.closest?.<HTMLElement>(SPOTLIT);
    if (!el) return;
    const r = el.getBoundingClientRect();
    el.style.setProperty("--mx", `${Math.round(e.clientX - r.left)}px`);
    el.style.setProperty("--my", `${Math.round(e.clientY - r.top)}px`);
  };
  doc.addEventListener("pointermove", onMove, { passive: true });
  return () => doc.removeEventListener("pointermove", onMove);
}
