import type { ReactNode } from "react";

export interface CardProps {
  title?: ReactNode;
  /** Sous-titre court (mono, discret) à côté du titre. */
  sub?: ReactNode;
  actions?: ReactNode;
  children: ReactNode;
  className?: string;
  /** Sans marge intérieure (tableaux pleine largeur). */
  flush?: boolean;
}

/**
 * Carte de contenu (surface niveau 2) : posée à plat sur le canvas, translucide, SANS flou et
 * jamais repliable. Les panneaux principaux restent toujours ouverts.
 */
export function Card({ title, sub, actions, children, className, flush }: CardProps) {
  return (
    <section className={`card surface-2${flush ? " card-flush" : ""}${className ? ` ${className}` : ""}`}>
      {(title || actions) && (
        <header className="card-head">
          {title && (
            <h2>
              {title}
              {sub && <span className="sub">{sub}</span>}
            </h2>
          )}
          {actions && <div className="card-actions">{actions}</div>}
        </header>
      )}
      <div className="card-body">{children}</div>
    </section>
  );
}
