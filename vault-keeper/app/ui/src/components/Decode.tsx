import { useEffect, useState } from "react";
import { decodeFrame } from "./scramble";

const DURATION = 520;

function decodeSeed(text: string, trigger?: number | string): number {
  const base = text.length * 31 + (text.charCodeAt(0) || 0);
  if (typeof trigger === "number") return base + trigger * 17;
  if (typeof trigger === "string") return base + trigger.length * 13 + (trigger.charCodeAt(0) || 0);
  return base;
}

function canAnimate(): boolean {
  const still = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
  return !still && typeof requestAnimationFrame === "function";
}

/**
 * Texte qui se décode depuis les glyphes du fond ASCII à chaque changement de `text`
 * (ou de `trigger` pour rejouer l'effet au retour sur une section gardée montée).
 * Le texte réel reste lisible par les lecteurs d'écran ; l'image animée est décorative.
 * Immobile si « réduire les animations ».
 */
export function Decode({ text, trigger }: { text: string; trigger?: number | string }) {
  const [frame, setFrame] = useState(() => (canAnimate() ? decodeFrame(text, 0, decodeSeed(text, trigger)) : text));
  useEffect(() => {
    if (!canAnimate()) {
      setFrame(text);
      return;
    }
    const seed = decodeSeed(text, trigger);
    setFrame(decodeFrame(text, 0, seed));
    const t0 = performance.now();
    let raf = 0;
    const tick = (now: number) => {
      const t = Math.min(1, (now - t0) / DURATION);
      setFrame(decodeFrame(text, t, seed));
      if (t < 1) raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [text, trigger]);
  return (
    <span className="decode">
      <span className="sr-only">{text}</span>
      <span aria-hidden="true">{frame}</span>
    </span>
  );
}
