import { useEffect, useRef, useState, type CSSProperties } from "react";
import { createPortal } from "react-dom";
import { parseHex } from "./glyphs";
import type { EngravingMsg } from "./engraving.worker";

export type Tint = "theme" | "nuit" | "sepia" | "amethyste" | "ocre";

/**
 * Fond « gravure » propre à l'écran Recherche. Placé en position fixe sur la
 * zone de contenu (sous la coque, au-dessus du fond global), rendu dans un Worker.
 * Le thread UI ne relaie que le pointeur (au plus un message par image).
 */
export function EngravingBackground({ anchor, tint, focus }: { anchor: HTMLElement | null; tint: Tint; focus: "center" | "column" }) {
  const host = useRef<HTMLDivElement>(null);
  const worker = useRef<Worker | null>(null);
  const [rect, setRect] = useState<{ left: number; top: number; width: number; height: number } | null>(null);
  const supported = typeof Worker !== "undefined" && typeof HTMLCanvasElement !== "undefined" && "transferControlToOffscreen" in HTMLCanvasElement.prototype;

  // suit la zone de contenu (redimensionnement de la fenêtre ou de la barre latérale)
  useEffect(() => {
    const zone = anchor?.closest<HTMLElement>(".content") ?? null;
    if (!zone) return;
    const upd = () => {
      const r = zone.getBoundingClientRect();
      setRect((p) => (p && p.left === r.left && p.top === r.top && p.width === r.width && p.height === r.height ? p : { left: r.left, top: r.top, width: r.width, height: r.height }));
    };
    upd();
    const ro = new ResizeObserver(upd);
    ro.observe(zone);
    window.addEventListener("resize", upd);
    return () => {
      ro.disconnect();
      window.removeEventListener("resize", upd);
    };
  }, [anchor]);

  const ready = !!rect;
  useEffect(() => {
    const el = host.current;
    if (!supported || !ready || !el) return;
    const canvas = document.createElement("canvas");
    el.appendChild(canvas);
    const w = new Worker(new URL("./engraving.worker.ts", import.meta.url), { type: "module" });
    worker.current = w;
    const send = (m: EngravingMsg, t?: Transferable[]) => w.postMessage(m, t ?? []);
    const reduced = window.matchMedia("(prefers-reduced-motion: reduce)");
    const r0 = el.getBoundingClientRect();
    const off = canvas.transferControlToOffscreen();
    send(
      {
        type: "init",
        canvas: off,
        width: r0.width,
        height: r0.height,
        dpr: Math.min(window.devicePixelRatio || 1, 2),
        ...colors(el),
        font: getComputedStyle(document.documentElement).getPropertyValue("--font-mono").trim() || "monospace",
        reduced: reduced.matches,
      },
      [off],
    );
    let px = 0, py = 0, rawX = 0, rawY = 0, moveFrame = 0;
    const move = (e: PointerEvent) => {
      rawX = e.clientX;
      rawY = e.clientY;
      if (moveFrame || document.hidden) return;
      moveFrame = requestAnimationFrame(() => {
        moveFrame = 0;
        const r = el.getBoundingClientRect();
        px = rawX - r.left;
        py = rawY - r.top;
        const inside = px >= 0 && py >= 0 && px <= r.width && py <= r.height;
        send({ type: "pointer", x: px, y: py, inside });
      });
    };
    const leave = () => {
      cancelAnimationFrame(moveFrame);
      moveFrame = 0;
      send({ type: "pointer", x: px, y: py, inside: false });
    };
    const vis = () => send({ type: "visibility", visible: !document.hidden, reduced: reduced.matches });
    window.addEventListener("pointermove", move, { passive: true });
    document.documentElement.addEventListener("pointerleave", leave);
    document.addEventListener("visibilitychange", vis);
    reduced.addEventListener("change", vis);
    vis();
    return () => {
      cancelAnimationFrame(moveFrame);
      window.removeEventListener("pointermove", move);
      document.documentElement.removeEventListener("pointerleave", leave);
      document.removeEventListener("visibilitychange", vis);
      reduced.removeEventListener("change", vis);
      w.terminate();
      worker.current = null;
      canvas.remove();
    };
  }, [supported, ready]);

  // taille
  useEffect(() => {
    if (rect) worker.current?.postMessage({ type: "resize", width: rect.width, height: rect.height, dpr: Math.min(window.devicePixelRatio || 1, 2) } satisfies EngravingMsg);
  }, [rect?.width, rect?.height]); // eslint-disable-line react-hooks/exhaustive-deps

  // teinte : changement de thème de l'app, du système ou du sélecteur
  useEffect(() => {
    const el = host.current;
    if (!el) return;
    const theme = () => worker.current?.postMessage({ type: "theme", ...colors(el) } satisfies EngravingMsg);
    theme();
    const dark = window.matchMedia("(prefers-color-scheme: dark)");
    dark.addEventListener("change", theme);
    const obs = new MutationObserver(theme);
    obs.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });
    return () => {
      dark.removeEventListener("change", theme);
      obs.disconnect();
    };
  }, [tint, ready]);

  if (!rect) return null;
  const style: CSSProperties = { left: rect.left, top: rect.top, width: rect.width, height: rect.height };
  return createPortal(
    <div className="engraving" data-tint={tint} data-focus={focus} style={style} aria-hidden="true">
      <div ref={host} className="engraving-canvas" />
      <div className="engraving-scrim" />
    </div>,
    document.body,
  );
}

function colors(el: HTMLElement) {
  const c = getComputedStyle(el);
  const v = (n: string, d: string) => c.getPropertyValue(n).trim() || d;
  const paper = v("--eng-paper", "#0a0910");
  const [r, g, b] = parseHex(paper);
  return { paper, ink: v("--eng-ink", "#c9bcff"), glow: v("--eng-glow", "#f0d8ff"), dark: 0.2126 * r + 0.7152 * g + 0.0722 * b < 128 };
}
