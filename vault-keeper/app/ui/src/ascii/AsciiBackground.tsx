import { useEffect, useRef } from "react";
import type { SceneState } from "./engine";

/** Fond ASCII animé, rendu hors du thread UI. S'arrête si la fenêtre est masquée. */
export function AsciiBackground({ state, enabled }: { state: Partial<SceneState>; enabled: boolean }) {
  const ref = useRef<HTMLDivElement>(null);
  const worker = useRef<Worker | null>(null);

  useEffect(() => {
    const host = ref.current;
    if (!enabled || !host || typeof Worker === "undefined" || !("transferControlToOffscreen" in HTMLCanvasElement.prototype)) return;
    // Un canvas neuf par montage : un canvas ne peut être transféré qu'une fois.
    const el = document.createElement("canvas");
    host.appendChild(el);
    const w = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
    worker.current = w;
    const css = getComputedStyle(document.documentElement);
    const off = el.transferControlToOffscreen();
    w.postMessage(
      {
        type: "init",
        canvas: off,
        width: window.innerWidth,
        height: window.innerHeight,
        dpr: Math.min(window.devicePixelRatio || 1, 2),
        color: css.getPropertyValue("--glyph").trim() || "#8884",
        hot: css.getPropertyValue("--glyph-hot").trim() || "#a8f8",
        font: css.getPropertyValue("--font-mono").trim() || "monospace",
      },
      [off],
    );
    const reduced = window.matchMedia("(prefers-reduced-motion: reduce)");
    const dark = window.matchMedia("(prefers-color-scheme: dark)");
    let onBattery = false;
    const vis = () => w.postMessage({ type: "visibility", visible: !document.hidden, reducedMotion: reduced.matches, onBattery });
    const resize = () => w.postMessage({ type: "resize", width: window.innerWidth, height: window.innerHeight, dpr: Math.min(window.devicePixelRatio || 1, 2) });
    const theme = () => {
      const c = getComputedStyle(document.documentElement);
      w.postMessage({ type: "theme", color: c.getPropertyValue("--glyph").trim(), hot: c.getPropertyValue("--glyph-hot").trim() });
    };
    // Mode économie sur batterie (API disponible selon la plateforme).
    const nav = navigator as Navigator & { getBattery?: () => Promise<{ charging: boolean; addEventListener: (e: string, f: () => void) => void }> };
    nav.getBattery?.().then((b) => {
      const upd = () => {
        onBattery = !b.charging;
        vis();
      };
      b.addEventListener("chargingchange", upd);
      upd();
    });
    document.addEventListener("visibilitychange", vis);
    window.addEventListener("resize", resize);
    reduced.addEventListener("change", vis);
    dark.addEventListener("change", theme);
    vis();
    return () => {
      document.removeEventListener("visibilitychange", vis);
      window.removeEventListener("resize", resize);
      reduced.removeEventListener("change", vis);
      dark.removeEventListener("change", theme);
      w.terminate();
      worker.current = null;
      el.remove();
    };
  }, [enabled]);

  useEffect(() => {
    worker.current?.postMessage({ type: "state", state });
  }, [state]);

  if (!enabled) return null;
  return <div ref={ref} className="ascii-bg" aria-hidden="true" />;
}
