// Inspecteur latéral (verre niveau 1). Échap ou clic hors de lui ferme ; le focus y entre sans être
// piégé (on peut revenir au tableau) et revient à l'élément d'origine à la fermeture.
import { useEffect, useId, useRef, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { CloseGlyph } from "./Modal";
import { useEscape, useFocusScope } from "./overlay";

export interface InspectorDrawerProps {
  open: boolean;
  onClose: () => void;
  title: ReactNode;
  /** Ligne de contexte sous le titre (mono). */
  sub?: ReactNode;
  children: ReactNode;
  /** Actions en pied (Réessayer, Purger…). */
  footer?: ReactNode;
}

/** Inspecteur latéral droit (380–440 px) : détail d'une ligne de tableau sans quitter la vue. */
export function InspectorDrawer({ open, onClose, title, sub, children, footer }: InspectorDrawerProps) {
  const ref = useRef<HTMLElement>(null);
  const titleId = useId();
  useFocusScope(ref, open, false);
  useEscape(open, onClose);
  useEffect(() => {
    if (!open) return;
    const onDown = (e: PointerEvent) => {
      const t = e.target as Element | null;
      if (!ref.current || !t || ref.current.contains(t)) return;
      // un clic dans une autre surface flottante (liste, info-bulle, modale) ne ferme pas l'inspecteur
      if (t.closest(".ui-listbox, .ui-tooltip, .ui-scrim")) return;
      onClose();
    };
    document.addEventListener("pointerdown", onDown, true);
    return () => document.removeEventListener("pointerdown", onDown, true);
  }, [open, onClose]);
  if (!open) return null;
  return createPortal(
    <aside ref={ref} role="dialog" aria-modal="false" aria-labelledby={titleId} tabIndex={-1} className="ui-drawer glass-1">
      <header className="ui-drawer-head">
        <div>
          <h2 id={titleId}>{title}</h2>
          {sub && <p className="mono">{sub}</p>}
        </div>
        <button type="button" className="icon-btn icon-btn-sm" aria-label="Fermer l'inspecteur" onClick={onClose}>
          <CloseGlyph />
        </button>
      </header>
      <div className="ui-drawer-body">{children}</div>
      {footer && <footer className="ui-drawer-foot">{footer}</footer>}
    </aside>,
    document.body,
  );
}
