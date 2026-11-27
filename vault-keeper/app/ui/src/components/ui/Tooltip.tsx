// Info-bulle ancrée : remplace les `title=` natifs (qui, dans la WebView, s'affichent coincés en
// haut à gauche). Portail dans <body>, position calculée depuis getBoundingClientRect, recalculée
// au défilement et au redimensionnement. S'ouvre au survol (après un court délai) et au focus clavier.
import { cloneElement, isValidElement, useCallback, useEffect, useId, useLayoutEffect, useRef, useState, type ReactElement, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { place, type Side } from "./anchor";
import { useEscape } from "./overlay";

export interface TooltipProps {
  /** Contenu (texte court ; 2 lignes max à l'écran). */
  content: ReactNode;
  /** Raccourci affiché à droite (ex. « ⌘K »). */
  shortcut?: string;
  side?: Side;
  /** Délai d'ouverture au survol, en ms. */
  delay?: number;
  /** Un seul élément focalisable (bouton, lien, cellule avec tabIndex). */
  children: ReactElement<Record<string, unknown>>;
}

export function Tooltip({ content, shortcut, side = "top", delay = 350, children }: TooltipProps) {
  const id = useId();
  const anchorRef = useRef<HTMLElement | null>(null);
  const tipRef = useRef<HTMLDivElement | null>(null);
  const timer = useRef<number | undefined>(undefined);
  const [open, setOpen] = useState(false);
  const [pos, setPos] = useState<{ top: number; left: number; side: Side } | null>(null);

  const show = useCallback(
    (now: boolean) => {
      window.clearTimeout(timer.current);
      if (now || delay <= 0) setOpen(true);
      else timer.current = window.setTimeout(() => setOpen(true), delay);
    },
    [delay],
  );
  const hide = useCallback(() => {
    window.clearTimeout(timer.current);
    setOpen(false);
    setPos(null);
  }, []);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  useEscape(open, hide);

  const reposition = useCallback(() => {
    const a = anchorRef.current;
    const t = tipRef.current;
    if (!a || !t) return;
    const r = a.getBoundingClientRect();
    setPos(place({ top: r.top, left: r.left, width: r.width, height: r.height }, { width: t.offsetWidth, height: t.offsetHeight }, { width: window.innerWidth, height: window.innerHeight }, side));
  }, [side]);

  useLayoutEffect(() => {
    if (!open) return;
    reposition();
    window.addEventListener("scroll", reposition, true);
    window.addEventListener("resize", reposition);
    return () => {
      window.removeEventListener("scroll", reposition, true);
      window.removeEventListener("resize", reposition);
    };
  }, [open, reposition]);

  if (!isValidElement(children)) return children;
  const own = children.props;
  const chain =
    (name: string, fn: (e: unknown) => void) =>
    (e: unknown): void => {
      (own[name] as ((e: unknown) => void) | undefined)?.(e);
      fn(e);
    };
  const trigger = cloneElement(children, {
    ref: (el: HTMLElement | null) => {
      anchorRef.current = el;
    },
    "aria-describedby": open ? id : (own["aria-describedby"] as string | undefined),
    onMouseEnter: chain("onMouseEnter", () => show(false)),
    onMouseLeave: chain("onMouseLeave", hide),
    onFocus: chain("onFocus", () => show(true)),
    onBlur: chain("onBlur", hide),
    onPointerDown: chain("onPointerDown", hide),
  });

  return (
    <>
      {trigger}
      {open &&
        createPortal(
          <div
            ref={tipRef}
            id={id}
            role="tooltip"
            className="ui-tooltip glass-1"
            data-side={pos?.side ?? side}
            style={pos ? { top: pos.top, left: pos.left } : { top: -9999, left: -9999, visibility: "hidden" }}
          >
            <span className="ui-tooltip-text">{content}</span>
            {shortcut && <kbd className="kbd">{shortcut}</kbd>}
          </div>,
          document.body,
        )}
    </>
  );
}
