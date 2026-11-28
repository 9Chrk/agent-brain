// Lueur qui suit le pointeur sur le filet des surfaces (cartes, panneaux, résultats).
// Un seul écouteur pour toute l'app : il pose --mx / --my sur la surface survolée, le CSS dessine
// la lueur (blanche, jamais colorée : le violet reste au cortex et au fond ASCII).
// Coupé si « réduire les animations ».

export const SPOTLIT = ".panel, .card, .hit, .vk-card";

export function installSpotlight(doc: Document = document): () => void {
  const reduced = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
  if (reduced) return () => {};
  let raf = 0;
  let lastX = 0;
  let lastY = 0;
  let target: Element | null = null;
  const onMove = (e: MouseEvent) => {
    lastX = e.clientX;
    lastY = e.clientY;
    target = e.target as Element | null;
    if (raf) return;
    raf = requestAnimationFrame(() => {
      raf = 0;
      const el = target?.closest?.<HTMLElement>(SPOTLIT);
      if (!el) return;
      const r = el.getBoundingClientRect();
      el.style.setProperty("--mx", `${Math.round(lastX - r.left)}px`);
      el.style.setProperty("--my", `${Math.round(lastY - r.top)}px`);
    });
  };
  doc.addEventListener("pointermove", onMove, { passive: true });
  return () => {
    if (raf) cancelAnimationFrame(raf);
    doc.removeEventListener("pointermove", onMove);
  };
}
