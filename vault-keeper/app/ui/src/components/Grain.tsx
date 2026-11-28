/**
 * Grain optique ultra-fin (1,4 %) pour le mode Liquid Glass : bruit fractal SVG inline,
 * fixe et décoratif. Inline plutôt qu'en URI data: dans le CSS (respect strict des frontières UI).
 * Monté uniquement lorsque Liquid Glass est activé.
 */
export function Grain() {
  return (
    <svg className="lg-grain" aria-hidden="true" focusable="false">
      <filter id="vk-lg-grain">
        <feTurbulence type="fractalNoise" baseFrequency="0.85" numOctaves={2} stitchTiles="stitch" />
        <feColorMatrix values="0 0 0 0 1  0 0 0 0 1  0 0 0 0 1  0 0 0 1 0" />
      </filter>
      <rect width="100%" height="100%" filter="url(#vk-lg-grain)" />
    </svg>
  );
}
