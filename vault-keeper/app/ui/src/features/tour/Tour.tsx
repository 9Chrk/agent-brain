import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { TOUR_STEPS, TOUR_UI } from "./steps";
import { isLast, placeBubble, spotlightRect, type BubblePlacement, type Rect } from "./tourEngine";
import "./tour.css";

const MARGIN = 8;
const BUBBLE_W = 340;
const MORPH_MS = 420;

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

function isInViewport(r: DOMRect, vw: number, vh: number, pad = 20): boolean {
  return r.top >= pad && r.left >= pad && r.bottom <= vh - pad && r.right <= vw - pad;
}

/** Visite guidée : projecteur qui glisse et se redimensionne en douceur entre chaque cible + bulle. */
export function Tour({ index, onPrev, onNext, onSkip, go }: Props) {
  const step = TOUR_STEPS[index];
  const total = TOUR_STEPS.length;
  const last = isLast({ index, status: "active" }, total);
  const bubbleRef = useRef<HTMLDivElement>(null);
  const nextRef = useRef<HTMLButtonElement>(null);
  const [spot, setSpot] = useState<Rect | null>(null);
  const [place, setPlace] = useState<BubblePlacement | null>(null);
  const [shown, setShown] = useState(false);
  const [morphing, setMorphing] = useState(false);
  const hasPlacedRef = useRef(false);
  const morphTimerRef = useRef<number | undefined>(undefined);

  const armMorph = useCallback(() => {
    if (reduced() || !hasPlacedRef.current) return;
    setMorphing(true);
    window.clearTimeout(morphTimerRef.current);
    morphTimerRef.current = window.setTimeout(() => setMorphing(false), MORPH_MS);
  }, []);

  const measure = useCallback(
    (animate: boolean) => {
      const el = findTarget(step.target);
      const vw = window.innerWidth;
      const vh = window.innerHeight;
      const r = el?.getBoundingClientRect();
      const raw = r ? { x: r.left, y: r.top, w: r.width, h: r.height } : null;
      const s = raw ? spotlightRect(raw, MARGIN, vw, vh) : null;
      const bw = Math.min(BUBBLE_W, vw - 24);
      const bh = bubbleRef.current?.offsetHeight ?? 180;
      const p = placeBubble(s, { w: bw, h: bh }, vw, vh, step.placement);
      if (animate) armMorph();
      setSpot((o) => (o && s && o.x === s.x && o.y === s.y && o.w === s.w && o.h === s.h ? o : s));
      setPlace((o) => (o && o.side === p.side && o.x === p.x && o.y === p.y ? o : p));
      hasPlacedRef.current = true;
    },
    [step, armMorph],
  );

  // Changement d'étape : garde le projecteur monté et visible pour glisser/redimensionner sans coupure.
  useEffect(() => {
    let raf1 = 0;
    let raf2 = 0;
    let found = false;
    if (step.page) go(step.page);

    const placeTarget = () => {
      if (found) return;
      if (step.page && !document.querySelector(`[data-screen-ready="${CSS.escape(step.page)}"]`)) return;
      const target = findTarget(step.target);
      if (!target) return;
      found = true;
      const r = target.getBoundingClientRect();
      if (!isInViewport(r, window.innerWidth, window.innerHeight)) {
        // Aligne instantanément le scroll avant la mesure : le projecteur fait une seule trajectoire nette.
        target.scrollIntoView?.({ block: "center", inline: "nearest", behavior: "auto" });
      }
      const shouldMorph = hasPlacedRef.current;
      raf1 = requestAnimationFrame(() => {
        measure(shouldMorph);
        setShown(true);
        // Re-mesure silencieuse à la trame suivante si la hauteur de la bulle a changé avec le nouveau texte.
        raf2 = requestAnimationFrame(() => measure(false));
      });
    };

    const observer = new MutationObserver(placeTarget);
    observer.observe(document.body, { childList: true, subtree: true, attributes: true, attributeFilter: ["data-screen-ready", "hidden"] });
    const timeout = window.setTimeout(() => {
      if (found) return;
      found = true;
      measure(hasPlacedRef.current);
      setShown(true);
    }, 3000);
    placeTarget();

    return () => {
      observer.disconnect();
      window.clearTimeout(timeout);
      cancelAnimationFrame(raf1);
      cancelAnimationFrame(raf2);
    };
  }, [go, step, measure]);

  useEffect(() => () => window.clearTimeout(morphTimerRef.current), []);

  useEffect(() => {
    if (shown) nextRef.current?.focus({ preventScroll: true });
  }, [shown, index]);

  // Recalcul sur redimensionnement / défilement manuel (suivi 1:1 sans couper le morphing initial).
  useLayoutEffect(() => {
    let raf = 0;
    const schedule = (cancelMorph: boolean) => {
      cancelAnimationFrame(raf);
      raf = requestAnimationFrame(() => {
        if (cancelMorph) setMorphing(false);
        measure(false);
      });
    };
    const onResizeOrScroll = () => schedule(true);
    const onObserve = () => schedule(false);
    window.addEventListener("resize", onResizeOrScroll);
    window.addEventListener("scroll", onResizeOrScroll, true);
    const ro = typeof ResizeObserver === "function" ? new ResizeObserver(onObserve) : null;
    ro?.observe(document.body);
    const el = findTarget(step.target);
    if (el) ro?.observe(el);
    return () => {
      window.removeEventListener("resize", onResizeOrScroll);
      window.removeEventListener("scroll", onResizeOrScroll, true);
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

  const bubblePos = place ?? { side: "center" as const, x: Math.max(12, (window.innerWidth - BUBBLE_W) / 2), y: Math.max(12, (window.innerHeight - 180) / 2) };

  return (
    <div className={`tour${shown ? " is-shown" : ""}${morphing ? " is-morphing" : ""}`}>
      <div className="tour-block" onClick={(e) => e.stopPropagation()} />
      {spot ? (
        <div
          className="tour-spot"
          aria-hidden="true"
          style={{ width: spot.w, height: spot.h, transform: `translate3d(${spot.x}px, ${spot.y}px, 0)` }}
        />
      ) : (
        <div className="tour-veil" aria-hidden="true" />
      )}
      <div
        ref={bubbleRef}
        className={`panel tour-bubble side-${bubblePos.side}`}
        role="dialog"
        aria-modal="true"
        aria-label={TOUR_UI.label}
        aria-labelledby="tour-title"
        style={{
          width: Math.min(BUBBLE_W, window.innerWidth - 24),
          transform: `translate3d(${bubblePos.x}px, ${bubblePos.y}px, 0)`,
        }}
      >
        <div className="tour-inner">
          <div className="tour-step-content" key={step.id}>
            <div className="panel-head">
              <h2 id="tour-title">{step.title}</h2>
              <span className="hint tour-count" aria-label={`étape ${index + 1} sur ${total}`}>
                {index + 1} / {total}
              </span>
            </div>
            <p className="tour-body" aria-live="polite">
              {step.body}
            </p>
          </div>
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
