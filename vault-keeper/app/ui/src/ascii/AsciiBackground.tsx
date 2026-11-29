import { useEffect, useRef } from "react";
import type { SceneState } from "./engine";
import { onFx } from "./bus";
import { normalizeRects, sameRects, type Rect } from "./mask";

/** Éléments dont le survol fait réagir les glyphes (aura autour du contour). */
const REACTIVE = "button, .btn, .nav, .chip, [data-glyph]";
/**
 * Zones de contenu : le fond s'éteint dessous (et s'estompe autour) pour ne jamais gêner la lecture.
 * Un écran peut ajouter `data-ascii-mask` sur n'importe quel élément.
 */
export const MASKED = ".sidebar, .topbar, .ticker, .panel, .card, .page-head, .feed, .home-stats, .dropzone, .empty-state, .toast, .palette, table, [class*='stat'], [data-ascii-mask]";
/** Texte posé hors des conteneurs ci-dessus (titres, paragraphes, champs…). */
const MASKED_TEXT = "h1, h2, h3, p, dl, ul, ol, pre, label, input, select, textarea, button, .row";
const MAX_RECTS = 96;

/** DPR plafonné à 1,5 : un décor estompé n'a pas besoin de la pleine résolution Retina. */
const maxDpr = () => Math.min(window.devicePixelRatio || 1, 1.5);

/**
 * Fond ASCII animé, rendu hors du thread UI. S'arrête si la fenêtre est masquée.
 * Le thread UI ne fait que relayer pointeur / clics / survols (au plus 1 message par image).
 */
export function AsciiBackground({ state, enabled, suspended = false }: { state: Partial<SceneState>; enabled: boolean; suspended?: boolean }) {
  const ref = useRef<HTMLDivElement>(null);
  const worker = useRef<Worker | null>(null);
  const syncVisibility = useRef<(() => void) | null>(null);
  const suspendedRef = useRef(suspended);
  suspendedRef.current = suspended;

  useEffect(() => {
    const host = ref.current;
    if (!enabled || !host || typeof Worker === "undefined" || !("transferControlToOffscreen" in HTMLCanvasElement.prototype)) return;
    // Un canvas neuf par montage : un canvas ne peut être transféré qu'une fois.
    const el = document.createElement("canvas");
    host.appendChild(el);
    const w = new Worker(new URL("./worker.ts", import.meta.url), { type: "module" });
    worker.current = w;
    const colors = () => {
      const c = getComputedStyle(document.documentElement);
      return {
        color: c.getPropertyValue("--glyph").trim() || "#8884",
        hot: c.getPropertyValue("--glyph-hot").trim() || "#a8f8",
        hot2: c.getPropertyValue("--glyph-hot2").trim() || "#fff",
      };
    };
    const off = el.transferControlToOffscreen();
    const reduced = window.matchMedia("(prefers-reduced-motion: reduce)");
    const dark = window.matchMedia("(prefers-color-scheme: dark)");
    w.postMessage(
      {
        type: "init",
        canvas: off,
        width: window.innerWidth,
        height: window.innerHeight,
        dpr: maxDpr(),
        visible: !document.hidden && !suspendedRef.current,
        reducedMotion: reduced.matches,
        ...colors(),
        font: getComputedStyle(document.documentElement).getPropertyValue("--font-mono").trim() || "monospace",
      },
      [off],
    );
    let onBattery = false;
    let disposed = false;
    let removeBatteryListener: (() => void) | undefined;
    const vis = () => {
      const visible = !document.hidden && !suspendedRef.current;
      if (visible) mask();
      else {
        focused = null;
        cancelAnimationFrame(pointerFrame);
        pointerFrame = 0;
      }
      w.postMessage({
        type: "visibility",
        visible,
        reducedMotion: reduced.matches,
        onBattery,
      });
    };
    const resize = () => {
      w.postMessage({ type: "resize", width: window.innerWidth, height: window.innerHeight, dpr: maxDpr() });
      mask();
    };
    const theme = () => w.postMessage({ type: "theme", ...colors() });
    // Mode économie sur batterie (API disponible selon la plateforme).
    const nav = navigator as Navigator & { getBattery?: () => Promise<EventTarget & { charging: boolean }> };
    nav.getBattery?.().then((b) => {
      if (disposed) return;
      const upd = () => {
        onBattery = !b.charging;
        vis();
      };
      b.addEventListener("chargingchange", upd);
      removeBatteryListener = () => b.removeEventListener("chargingchange", upd);
      upd();
    }).catch(() => {}); // cette sonde est optionnelle

    // pointeur → sillage (regroupé : au plus un message par image)
    let px = -1, py = -1, pointerFrame = 0;
    const move = (e: PointerEvent) => {
      if (suspendedRef.current || document.hidden) return;
      px = e.clientX;
      py = e.clientY;
      if (pointerFrame) return;
      pointerFrame = requestAnimationFrame(() => {
        pointerFrame = 0;
        if (!suspendedRef.current && !document.hidden) w.postMessage({ type: "pointer", x: px, y: py });
      });
    };
    const down = (e: PointerEvent) => {
      if (!suspendedRef.current) w.postMessage({ type: "ripple", x: e.clientX, y: e.clientY, kind: "click" });
    };
    let focused: Element | null = null;
    const over = (e: PointerEvent) => {
      if (suspendedRef.current) return;
      const t = (e.target as Element | null)?.closest?.(REACTIVE) ?? null;
      if (t === focused) return;
      focused = t;
      if (!t) return w.postMessage({ type: "focus", rect: null });
      const r = t.getBoundingClientRect();
      w.postMessage({ type: "focus", rect: { x0: r.left, y0: r.top, x1: r.right, y1: r.bottom } });
    };
    const leave = () => {
      cancelAnimationFrame(pointerFrame);
      pointerFrame = 0;
      focused = null;
      if (!suspendedRef.current) w.postMessage({ type: "focus", rect: null });
    };
    const scroll = () => {
      if (suspendedRef.current) return;
      if (focused) leave();
      mask();
    };
    // masque de lisibilité : rectangles du contenu, recalculés au plus une fois par image et
    // envoyés seulement s'ils ont changé.
    let sent: Rect[] = [];
    let maskFrame = 0;
    const sendMask = () => {
      maskFrame = 0;
      if (suspendedRef.current || document.hidden) return;
      const vw = window.innerWidth, vh = window.innerHeight;
      const raw: Rect[] = [];
      const add = (el: Element) => {
        const r = el.getBoundingClientRect();
        if (r.bottom < 0 || r.top > vh || r.width === 0 || r.height === 0) return;
        raw.push({ x0: r.left, y0: r.top, x1: r.right, y1: r.bottom });
      };
      for (const el of document.querySelectorAll(MASKED)) {
        if (raw.length >= MAX_RECTS) break;
        add(el);
      }
      for (const el of document.querySelectorAll(MASKED_TEXT)) {
        if (raw.length >= MAX_RECTS) break;
        if (!el.parentElement?.closest(MASKED)) add(el);
      }
      const rects = normalizeRects(raw, vw, vh);
      if (sameRects(rects, sent)) return;
      sent = rects;
      w.postMessage({ type: "mask", rects });
    };
    const mask = () => {
      if (maskFrame || suspendedRef.current || document.hidden) return;
      maskFrame = requestAnimationFrame(sendMask);
    };
    const mo = new MutationObserver(mask);
    mo.observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ["hidden", "aria-expanded", "data-collapsed"] });
    const ro = new ResizeObserver(mask);
    ro.observe(document.body);
    const content = document.querySelector(".content");
    if (content) ro.observe(content);
    document.addEventListener("animationend", mask, true);
    mask();

    const unFx = onFx((f) => {
      if (suspendedRef.current) return;
      if (f.kind === "sweep") w.postMessage({ type: "sweep" });
      else w.postMessage({ type: "ripple", x: f.x, y: f.y, kind: f.kind });
    });

    window.addEventListener("pointermove", move, { passive: true });
    window.addEventListener("pointerdown", down, { passive: true });
    document.addEventListener("pointerover", over, { passive: true });
    document.documentElement.addEventListener("pointerleave", leave);
    window.addEventListener("scroll", scroll, { capture: true, passive: true });
    document.addEventListener("visibilitychange", vis);
    window.addEventListener("resize", resize);
    reduced.addEventListener("change", vis);
    dark.addEventListener("change", theme);
    const themeObs = new MutationObserver(() => {
      theme();
      mask();
    });
    themeObs.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme", "data-material"] });
    // Mesure (DevTools / tests headless) : coût par image du Worker, en ms.
    const win = window as Window & { __vkAsciiStats?: () => Promise<unknown> };
    win.__vkAsciiStats = () =>
      new Promise((res) => {
        const h = (e: MessageEvent) => {
          if (e.data?.type !== "stats") return;
          w.removeEventListener("message", h);
          res(e.data);
        };
        w.addEventListener("message", h);
        w.postMessage({ type: "stats" });
      });
    syncVisibility.current = vis;
    return () => {
      disposed = true;
      syncVisibility.current = null;
      removeBatteryListener?.();
      cancelAnimationFrame(pointerFrame);
      cancelAnimationFrame(maskFrame);
      delete win.__vkAsciiStats;
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerdown", down);
      document.removeEventListener("pointerover", over);
      document.documentElement.removeEventListener("pointerleave", leave);
      window.removeEventListener("scroll", scroll, { capture: true });
      document.removeEventListener("visibilitychange", vis);
      window.removeEventListener("resize", resize);
      reduced.removeEventListener("change", vis);
      dark.removeEventListener("change", theme);
      themeObs.disconnect();
      mo.disconnect();
      ro.disconnect();
      document.removeEventListener("animationend", mask, true);
      unFx();
      w.terminate();
      worker.current = null;
      el.remove();
    };
  }, [enabled]);

  useEffect(() => {
    syncVisibility.current?.();
  }, [enabled, suspended]);

  useEffect(() => {
    worker.current?.postMessage({ type: "state", state });
  }, [state]);

  if (!enabled) return null;
  return (
    <>
      <div ref={ref} className="ascii-bg" aria-hidden="true" style={suspended ? { display: "none" } : undefined} />
      <div className="vignette" aria-hidden="true" style={suspended ? { display: "none" } : undefined} />
    </>
  );
}
