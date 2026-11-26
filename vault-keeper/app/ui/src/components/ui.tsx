import { useId, useState, type ReactNode } from "react";
import { STATE_LABEL, type Job } from "../ipc/api";
import { panelKey, usePref } from "./collapse";

export interface PanelProps {
  title: string;
  actions?: ReactNode;
  children: ReactNode;
  /** Identifiant de mémorisation du repli (défaut : dérivé du titre, compteur retiré). */
  id?: string;
  /** Repliable en cliquant l'en-tête (défaut : oui). */
  collapsible?: boolean;
  /** État au premier affichage (défaut : déplié). */
  defaultOpen?: boolean;
}

/**
 * Panneau. L'en-tête est un bouton qui replie / déplie le contenu ; l'état est mémorisé par id
 * (`vk.panel.<id>`). Les actions restent cliquables à part et sont masquées une fois replié.
 */
export function Panel({ title, actions, children, id, collapsible = true, defaultOpen = true }: PanelProps) {
  const bodyId = useId();
  const [open, setOpen] = usePref<boolean>(panelKey(id, title), defaultOpen);
  const [opening, setOpening] = useState(false);
  const isOpen = !collapsible || open;
  const toggle = () => {
    setOpening(!open);
    setOpen(!open);
  };
  return (
    <section className={`panel${isOpen ? "" : " folded"}`}>
      <header className="panel-head">
        {collapsible ? (
          <h2>
            <button type="button" className="panel-toggle" aria-expanded={isOpen} aria-controls={bodyId} onClick={toggle}>
              <span className="chev" aria-hidden="true">
                ▾
              </span>
              {title}
            </button>
          </h2>
        ) : (
          <h2>{title}</h2>
        )}
        {actions && isOpen && <div className="row">{actions}</div>}
      </header>
      <div id={bodyId} className={`panel-body${opening ? " opening" : ""}`} hidden={!isOpen} onAnimationEnd={() => setOpening(false)}>
        {children}
      </div>
    </section>
  );
}

export function StateTag({ job }: { job: Job }) {
  return <span className={`tag tag-${job.state}`}>{STATE_LABEL[job.state]}</span>;
}

const STAGES = ["detect", "convert", "archive", "redact", "classify", "route", "distill", "plan", "review", "apply", "garden"] as const;

/** Progression étape par étape (le fil d'activité montre où en est chaque job). */
export function StageBar({ job }: { job: Job }) {
  const idx = STAGES.indexOf(job.stage);
  const done = job.state === "applied";
  return (
    <div className="stagebar" title={`étape : ${job.stage}`} aria-label={`étape ${idx + 1} sur ${STAGES.length} : ${job.stage}`}>
      {STAGES.map((s, i) => (
        <span key={s} className={done || i < idx ? "on" : i === idx ? "cur" : ""} />
      ))}
    </div>
  );
}

/** Texte brut uniquement : aucun HTML n'est jamais interprété (anti-XSS par construction). */
export function Pre({ text, className }: { text: string; className?: string }) {
  return <pre className={className ?? "pre"}>{text}</pre>;
}

/** État vide : un glyphe, une phrase qui dit quoi faire (jamais juste « rien ici »). */
export function Empty({ children }: { children: ReactNode }) {
  return (
    <div className="empty-state">
      <span className="empty-glyph" aria-hidden="true">
        ◇
      </span>
      <span>{children}</span>
    </div>
  );
}
