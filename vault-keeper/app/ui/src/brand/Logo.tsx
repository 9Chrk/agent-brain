import { useId } from "react";

/**
 * Logo Vault Keeper : diamant taille brillant vu de profil (couronne large, pavillon en pointe)
 * avec un trou de serrure gravé dans le pavillon — le gardien du coffre.
 * Dessin original (aucune reprise du logo d'Obsidian, marque déposée).
 * `mono` : version monochrome (barre de menus, favicon monochrome) en `currentColor`.
 */
export const FACETS: { d: string; fill: string; mono: number }[] = [
  // couronne
  { d: "M4 26 L20 12 L18 26 Z", fill: "#7c5cf0", mono: 0.55 },
  { d: "M20 12 L32 26 L18 26 Z", fill: "#a58bff", mono: 0.8 },
  { d: "M20 12 L44 12 L32 26 Z", fill: "#e4d8ff", mono: 1 },
  { d: "M44 12 L46 26 L32 26 Z", fill: "#b79cff", mono: 0.72 },
  { d: "M44 12 L60 26 L46 26 Z", fill: "#6a48e0", mono: 0.45 },
  // pavillon
  { d: "M4 26 L18 26 L32 58 Z", fill: "#4a2bb8", mono: 0.38 },
  { d: "M18 26 L32 26 L32 58 Z", fill: "#9474ff", mono: 0.75 },
  { d: "M32 26 L46 26 L32 58 Z", fill: "#5d3bd0", mono: 0.5 },
  { d: "M46 26 L60 26 L32 58 Z", fill: "#33197f", mono: 0.28 },
];
export const KEYHOLE = "M32 31.2 a3.8 3.8 0 0 1 2 7.03 L34.9 45 H29.1 L30 38.23 A3.8 3.8 0 0 1 32 31.2 Z";

export function Logo({ size = 24, mono = false, title = "Vault Keeper" }: { size?: number; mono?: boolean; title?: string }) {
  const id = useId().replace(/:/g, "");
  return (
    <svg width={size} height={size} viewBox="0 0 64 64" role="img" aria-label={title} className="logo">
      <defs>
        <mask id={`k${id}`}>
          <rect width="64" height="64" fill="#fff" />
          <path d={KEYHOLE} fill="#000" />
        </mask>
        <linearGradient id={`s${id}`} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#fff" stopOpacity=".35" />
          <stop offset=".5" stopColor="#fff" stopOpacity="0" />
        </linearGradient>
      </defs>
      <g mask={`url(#k${id})`}>
        {FACETS.map((f) => (
          <path key={f.d} d={f.d} fill={mono ? "currentColor" : f.fill} fillOpacity={mono ? f.mono : 1} stroke={mono ? "none" : "#ffffff40"} strokeWidth=".6" strokeLinejoin="round" />
        ))}
        {!mono && <path d="M4 26 L20 12 L44 12 L60 26 L32 58 Z" fill={`url(#s${id})`} />}
      </g>
    </svg>
  );
}
