import { useId } from "react";
import "./logo.css";

/**
 * Emblème vectoriel Synapse : deux prismes corticaux symétriques reliés par un cœur synaptique.
 * Lisible de 16 px (favicon / barre de menus) à 1024 px (icône d'app OS).
 * - `mono` : monochrome `currentColor` sans reflet.
 * - défaut : facettes adaptées au thème courant (`currentColor`) + cœur lumineux accentué.
 */
export function Logo({ size = 24, mono = false, title = "Synapse" }: { size?: number; mono?: boolean; title?: string }) {
  const id = useId().replace(/:/g, "");
  const gradCore = `syn-core-${id}`;
  const gradGlint = `syn-glint-${id}`;
  const maskId = `syn-mask-${id}`;

  const hemispheres = (fill?: string) => (
    <>
      {/* Hémisphère gauche */}
      <path d="M29 8L10 20L20.5 26.2Z" fill={fill ?? "currentColor"} fillOpacity={fill ? 1 : 0.96} />
      <path d="M29 8L29 20.2L20.5 26.2Z" fill={fill ?? "currentColor"} fillOpacity={fill ? 1 : 0.72} />
      <path d="M10 20L20.5 26.2L20.5 37.8L10 44Z" fill={fill ?? "currentColor"} fillOpacity={fill ? 1 : 0.62} />
      <path d="M10 44L20.5 37.8L29 56Z" fill={fill ?? "currentColor"} fillOpacity={fill ? 1 : 0.44} />
      <path d="M20.5 37.8L29 43.8L29 56Z" fill={fill ?? "currentColor"} fillOpacity={fill ? 1 : 0.78} />

      {/* Hémisphère droit (symétrie axiale x = 32) */}
      <path d="M35 8L54 20L43.5 26.2Z" fill={fill ?? "currentColor"} fillOpacity={fill ? 1 : 0.88} />
      <path d="M35 8L35 20.2L43.5 26.2Z" fill={fill ?? "currentColor"} fillOpacity={fill ? 1 : 0.64} />
      <path d="M54 20L43.5 26.2L43.5 37.8L54 44Z" fill={fill ?? "currentColor"} fillOpacity={fill ? 1 : 0.54} />
      <path d="M54 44L43.5 37.8L35 56Z" fill={fill ?? "currentColor"} fillOpacity={fill ? 1 : 0.38} />
      <path d="M43.5 37.8L35 43.8L35 56Z" fill={fill ?? "currentColor"} fillOpacity={fill ? 1 : 0.7} />
    </>
  );

  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 64 64"
      fill="none"
      role="img"
      aria-label={title}
      className={`logo logo-synapse${mono ? " logo-mono" : ""}`}
    >
      {!mono && (
        <defs>
          <linearGradient id={gradCore} x1="32" y1="21" x2="32" y2="43" gradientUnits="userSpaceOnUse">
            <stop offset="0%" stopColor="#e2dbff" />
            <stop offset="48%" stopColor="#9d8cff" />
            <stop offset="100%" stopColor="#6c56e8" />
          </linearGradient>
          <mask id={maskId} maskUnits="userSpaceOnUse" x="0" y="0" width="64" height="64">
            {hemispheres("#fff")}
            <path d="M32 22L39 32L32 42L25 32Z" fill="#fff" />
          </mask>
          <linearGradient id={gradGlint} x1="0" y1="0" x2="1" y2="0">
            <stop offset="0%" stopColor="#fff" stopOpacity="0" />
            <stop offset="50%" stopColor="#fff" stopOpacity="0.55" />
            <stop offset="100%" stopColor="#fff" stopOpacity="0" />
          </linearGradient>
        </defs>
      )}
      <g className="logo-prism">{hemispheres()}</g>
      <path
        className="logo-core"
        d="M32 22L39 32L32 42L25 32Z"
        fill={mono ? "currentColor" : `url(#${gradCore})`}
        fillOpacity={mono ? 0.95 : 1}
      />
      {!mono && (
        <>
          <path d="M32 22L39 32L32 32Z" fill="#fff" fillOpacity="0.28" />
          <g mask={`url(#${maskId})`} aria-hidden="true">
            <rect className="logo-glint" x="0" y="0" width="24" height="64" fill={`url(#${gradGlint})`} />
          </g>
        </>
      )}
    </svg>
  );
}
