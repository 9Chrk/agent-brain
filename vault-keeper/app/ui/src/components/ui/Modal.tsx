// Modale (verre niveau 1). Portail dans <body>, Échap ferme, focus piégé dedans puis rendu à
// l'élément d'origine, fond bloqué par un voile.
import { useId, useRef, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { useEscape, useFocusScope } from "./overlay";

export interface ModalProps {
  open: boolean;
  onClose: () => void;
  title: ReactNode;
  /** Phrase sous le titre (reliée par aria-describedby). */
  description?: ReactNode;
  children: ReactNode;
  /** Boutons alignés à droite en pied de modale. */
  footer?: ReactNode;
  size?: "sm" | "md" | "lg";
  /** Clic sur le voile = fermeture (défaut : oui). */
  dismissible?: boolean;
}

export function CloseGlyph() {
  return (
    <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden="true">
      <path d="M3.5 3.5l7 7m0-7-7 7" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />
    </svg>
  );
}

export function Modal({ open, onClose, title, description, children, footer, size = "md", dismissible = true }: ModalProps) {
  const ref = useRef<HTMLDivElement>(null);
  const titleId = useId();
  const descId = useId();
  useFocusScope(ref, open, true);
  useEscape(open, onClose);
  if (!open) return null;
  return createPortal(
    <div
      className="ui-scrim"
      onPointerDown={(e) => {
        if (dismissible && e.target === e.currentTarget) onClose();
      }}
    >
      <div ref={ref} role="dialog" aria-modal="true" aria-labelledby={titleId} aria-describedby={description ? descId : undefined} tabIndex={-1} className={`ui-modal ui-modal-${size} glass-1`}>
        <header className="ui-modal-head">
          <div>
            <h2 id={titleId}>{title}</h2>
            {description && <p id={descId}>{description}</p>}
          </div>
          <button type="button" className="icon-btn icon-btn-sm" aria-label="Fermer" onClick={onClose}>
            <CloseGlyph />
          </button>
        </header>
        <div className="ui-modal-body">{children}</div>
        {footer && <footer className="ui-modal-foot">{footer}</footer>}
      </div>
    </div>,
    document.body,
  );
}
