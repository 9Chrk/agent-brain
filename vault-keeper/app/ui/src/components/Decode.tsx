import { useEffect, useState } from "react";
import { decodeFrame } from "./scramble";

const DURATION = 520;

/**
 * Texte qui se décode depuis les glyphes du fond ASCII à chaque changement de `text`.
 * Le texte réel reste lisible par les lecteurs d'écran ; l'image animée est décorative.
 * Immobile si « réduire les animations ».
 */
export function Decode({ text }: { text: string }) {
  const [frame, setFrame] = useState(text);
  useEffect(() => {
    const still = typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (still || typeof requestAnimationFrame !== "function") {
      setFrame(text);
      return;
    }
    const seed = text.length * 31 + text.charCodeAt(0);
    const t0 = performance.now();
    let raf = 0;
    const tick = (now: number) => {
      const t = Math.min(1, (now - t0) / DURATION);
      setFrame(decodeFrame(text, t, seed));
      if (t < 1) raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [text]);
  return (
    <span className="decode">
      <span className="sr-only">{text}</span>
      <span aria-hidden="true">{frame}</span>
    </span>
  );
}
