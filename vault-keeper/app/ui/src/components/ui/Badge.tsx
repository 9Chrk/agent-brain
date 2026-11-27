import type { ReactNode } from "react";

export type Tone = "neutral" | "accent" | "ok" | "warn" | "danger";

/** Compteur compact (navigation, onglets). Rien n'est rendu à 0 sauf `showZero`. */
export function Badge({ count, tone = "accent", label, showZero = false }: { count: number; tone?: Tone; label?: string; showZero?: boolean }) {
  if (count <= 0 && !showZero) return null;
  const text = count > 999 ? "999+" : String(count);
  return (
    <span className={`ui-badge tone-${tone} num`} aria-label={label ? `${count} ${label}` : undefined}>
      {text}
    </span>
  );
}

/** Pastille d'état (OK / 404 / Erreur, En cours…) : point de couleur + libellé, jamais la couleur seule. */
export function Pill({ tone = "neutral", dot = true, children }: { tone?: Tone; dot?: boolean; children: ReactNode }) {
  return (
    <span className={`ui-pill tone-${tone}`}>
      {dot && <span className="ui-pill-dot" aria-hidden="true" />}
      {children}
    </span>
  );
}
