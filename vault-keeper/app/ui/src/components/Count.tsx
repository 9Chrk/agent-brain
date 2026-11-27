import { useEffect, useRef, useState } from "react";

/** Interpolation d'un compteur (ease-out cubique) : pure, testée. */
export function tween(from: number, to: number, t: number): number {
  const k = Math.min(1, Math.max(0, t));
  const e = 1 - (1 - k) ** 3;
  return Math.round(from + (to - from) * e);
}

/**
 * Chiffre qui roule jusqu'à sa nouvelle valeur (≈ 600 ms) au lieu de sauter.
 * Respecte « réduire les animations » : la valeur s'affiche directement.
 */
export function Count({ value, format = String }: { value: number; format?: (n: number) => string }) {
  const [shown, setShown] = useState(value);
  const from = useRef(value);
  useEffect(() => {
    const start = from.current;
    if (start === value || window.matchMedia("(prefers-reduced-motion: reduce)").matches) {
      from.current = value;
      setShown(value);
      return;
    }
    const t0 = performance.now();
    let raf = 0;
    const step = (now: number) => {
      const t = (now - t0) / 600;
      const v = tween(start, value, t);
      setShown(v);
      from.current = v;
      if (t < 1) raf = requestAnimationFrame(step);
    };
    raf = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf);
  }, [value]);
  return <span className="count">{format(shown)}</span>;
}
