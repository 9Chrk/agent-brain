import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { TOUR_STEPS, TOUR_UI } from "./steps";
import { isLast, placeBubble, spotlightRect, type BubblePlacement, type Rect } from "./tourEngine";
import "./tour.css";

const MARGIN = 8;
const BUBBLE_W = 340;

interface Props {
  index: number;
  onPrev: () => void;
  onNext: () => void;
  onSkip: () => void;
  go: (page: string) => void;
}

const reduced = () => typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;

function findTarget(name: string): HTMLElement | null {
  const el = document.querySelector<HTMLElement>(`[data-tour="${CSS.escape(name)}"]`);
  if (!el) return null;
  const r = el.getBoundingClientRect();
  return r.width > 0 && r.height > 0 ? el : null;
}

/** Visite guidée : projecteur sur l'élément expliqué + bulle (voir features/tour/steps.ts pour le contenu). */
export function Tour({ index, onPrev, onNext, onSkip, go }: Props) {
  const step = TOUR_STEPS[index];
  const total = TOUR_STEPS.length;
  const last = isLast({ index, status: "active" }, total);
  const bubbleRef = useRef<HTMLDivElement>(null);
  const nextRef = useRef<HTMLButtonElement>(null);
  const [spot, setSpot] = useState<Rect | null>(null);
  const [place, setPlace] = useState<BubblePlacement>({ side: "center", x: -9999, y: -9999 });
  const [shown, setShown] = useState(false);

  const measure = useCallback(() => {
    const el = findTarget(step.target);
    const vw = window.innerWidth;
    const vh = window.innerHeight;
    const r = el?.getBoundingClientRect();
    const raw = r ? { x: r.left, y: r.top, w: r.width, h: r.height } : null;
    const s = raw ? spotlightRect(raw, MARGIN, vw, vh) : null;
    setSpot((o) => (o && s && o.x === s.x && o.y === s.y && o.w === s.w && o.h === s.h ? o : s));
    const bw = Math.min(BUBBLE_W, vw - 24);
    const bh = bubbleRef.current?.offsetHeight ?? 180;
    const p = placeBubble(s, { w: bw, h: bh }, vw, vh, step.placement);
    setPlace((o) => (o.side === p.side && o.x === p.x && o.y === p.y ? o : p));
  }, [step]);

  // Wait for the lazy route and its target before placing the spotlight.
  useEffect(() => {
    let raf = 0;
    let target: HTMLElement | null = null;
    setShown(false);
    if (step.page) go(step.page);

    const followTarget = () => {
      if (target) return;
      if (step.page && !document.querySelector(`[data-screen-ready="${CSS.escape(step.page)}"]`)) return;
      target = findTarget(step.target);
      if (!target) return;
      target.scrollIntoView({ block: "center", inline: "nearest", behavior: reduced() ? "auto" : "smooth" });
      const started = performance.now();
      const loop = () => {
        measure();
        if (performance.now() - started < 700) raf = requestAnimationFrame(loop);
      };
      loop();
      setShown(true);
    };
    const observer = new MutationObserver(followTarget);
    observer.observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ["data-screen-ready", "hidden"] });
    const timeout = window.setTimeout(() => {
      // Keep the step usable if a feature is unavailable or takes a long time to load.
      if (target) return;
      measure();
      setShown(true);
    }, 3000);
    followTarget();
    return () => {
      observer.disconnect();
      window.clearTimeout(timeout);
      cancelAnimationFrame(raf);
    };
  }, [go, step, measure]);

  useEffect(() => {
    if (shown) nextRef.current?.focus({ preventScroll: true });
  }, [shown]);

  // recalcul sur redimensionnement / défilement / changement de taille de la cible
  useLayoutEffect(() => {
    let raf = 0;
    const schedule = () => {
      cancelAnimationFrame(raf);
      raf = requestAnimationFrame(measure);
    };
    window.addEventListener("resize", schedule);
    window.addEventListener("scroll", schedule, true);
    const ro = typeof ResizeObserver === "function" ? new ResizeObserver(schedule) : null;
    ro?.observe(document.body);
    const el = findTarget(step.target);
    if (el) ro?.observe(el);
    return () => {
      window.removeEventListener("resize", schedule);
      window.removeEventListener("scroll", schedule, true);
      ro?.disconnect();
      cancelAnimationFrame(raf);
    };
  }, [measure, step, shown]);

  // focus : mémorisé à l'ouverture de la visite, rendu à la fermeture seulement
  useEffect(() => {
    const prevFocus = document.activeElement as HTMLElement | null;
    return () => prevFocus?.focus?.({ preventScroll: true });
  }, []);

  // clavier : → ← Entrée Échap ; Tab reste dans la bulle
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        onSkip();
      } else if (e.key === "ArrowRight") {
        e.preventDefault();
        onNext();
      } else if (e.key === "ArrowLeft") {
        e.preventDefault();
        onPrev();
      } else if (e.key === "Enter" && !(e.target instanceof HTMLButtonElement)) {
        e.preventDefault();
        onNext();
      } else if (e.key === "Tab") {
        const f = Array.from(bubbleRef.current?.querySelectorAll<HTMLElement>("button:not(:disabled)") ?? []);
        if (!f.length) return;
        const i = f.indexOf(document.activeElement as HTMLElement);
        e.preventDefault();
        f[(i + (e.shiftKey ? -1 : 1) + f.length) % f.length].focus();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => {
      window.removeEventListener("keydown", onKey, true);
    };
  }, [onNext, onPrev, onSkip]);

  return (
    <div className={`tour ${shown ? "is-shown" : ""}`}>
      <div className="tour-block" onClick={(e) => e.stopPropagation()} />
      {spot ? (
        <div className="tour-spot" aria-hidden="true" style={{ width: spot.w, height: spot.h, transform: `translate(${spot.x}px, ${spot.y}px)` }} />
      ) : (
        <div className="tour-veil" aria-hidden="true" />
      )}
      <div
        ref={bubbleRef}
        className={`panel tour-bubble side-${place.side}`}
        role="dialog"
        aria-modal="true"
        aria-label={TOUR_UI.label}
        aria-labelledby="tour-title"
        style={{ width: Math.min(BUBBLE_W, window.innerWidth - 24), transform: `translate(${place.x}px, ${place.y}px)` }}
      >
        <div className="tour-inner">
          <div className="panel-head">
            <h2 id="tour-title">{step.title}</h2>
            <span className="hint tour-count" aria-label={`étape ${index + 1} sur ${total}`}>
              {index + 1} / {total}
            </span>
          </div>
          <p className="tour-body" aria-live="polite">
            {step.body}
          </p>
          <div className="row tour-actions">
            <button type="button" className="btn btn-ghost btn-sm" onClick={onSkip}>
              {TOUR_UI.skip}
            </button>
            <span className="spacer" />
            <button type="button" className="btn btn-sm" onClick={onPrev} disabled={index === 0}>
              {TOUR_UI.prev}
            </button>
            <button ref={nextRef} type="button" className="btn btn-sm btn-primary" onClick={onNext}>
              {last ? TOUR_UI.finish : TOUR_UI.next}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
