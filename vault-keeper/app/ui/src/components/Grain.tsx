/**
 * Grain du canvas (1,5 %, voir --noise-opacity) : bruit fractal SVG inline, fixe et décoratif.
 * Inline plutôt qu'en URI data: dans le CSS : aucun xmlns / URL dans les sources (garde-fou UI).
 */
export function Grain() {
  return (
    <svg className="canvas-grain" aria-hidden="true" focusable="false">
      <filter id="vk-grain">
        <feTurbulence type="fractalNoise" baseFrequency="0.9" numOctaves={2} stitchTiles="stitch" />
        <feColorMatrix values="0 0 0 0 1  0 0 0 0 1  0 0 0 0 1  0 0 0 1 0" />
      </filter>
      <rect width="100%" height="100%" filter="url(#vk-grain)" />
    </svg>
  );
}
