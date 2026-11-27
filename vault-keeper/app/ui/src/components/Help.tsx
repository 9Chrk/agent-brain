import { useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { GLOSSARY } from "../help/glossary";
import "./help.css";

/** Petite bulle d'aide « ? » : s'ouvre au clic et au focus clavier, se ferme sur Échap ou clic dehors. */
export function Help({ term }: { term: string }) {
  const entry = GLOSSARY[term];
  const id = useId();
  const [open, setOpen] = useState(false);
  const [shift, setShift] = useState(0);
  const root = useRef<HTMLSpanElement>(null);
  const pop = useRef<HTMLSpanElement>(null);
  const byFocus = useRef(false);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: PointerEvent) => {
      if (!root.current?.contains(e.target as Node)) setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        setOpen(false);
      }
    };
    document.addEventListener("pointerdown", onDown);
    document.addEventListener("keydown", onKey, true);
    return () => {
      document.removeEventListener("pointerdown", onDown);
      document.removeEventListener("keydown", onKey, true);
    };
  }, [open]);

  // garde la bulle dans la fenêtre (décalage horizontal seulement)
  useLayoutEffect(() => {
    if (!open || !pop.current) return;
    const r = pop.current.getBoundingClientRect();
    const base = r.left - shift;
    const vw = window.innerWidth;
    setShift(Math.round(Math.min(0, vw - 12 - (base + r.width)) + Math.max(0, 12 - base)));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);

  if (!entry) return null;
  return (
    <span className="help" ref={root}>
      <button
        type="button"
        className="help-btn"
        aria-label={`Aide : ${entry.label}`}
        aria-expanded={open}
        aria-describedby={open ? id : undefined}
        onFocus={() => {
          byFocus.current = !open;
          setOpen(true);
        }}
        onClick={() => {
          if (byFocus.current) byFocus.current = false;
          else setOpen((o) => !o);
        }}
      >
        ?
      </button>
      {open && (
        <span ref={pop} id={id} role="tooltip" className="help-pop panel" style={{ transform: `translateX(${shift}px)` }}>
          <b>{entry.label}</b>
          <span>{entry.text}</span>
        </span>
      )}
    </span>
  );
}
