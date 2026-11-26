import type { ReactNode } from "react";
import { STATE_LABEL, type Job } from "../ipc/api";

export function Panel({ title, actions, tour, children }: { title: string; actions?: ReactNode; tour?: string; children: ReactNode }) {
  return (
    <section className="panel" data-tour={tour}>
      <header className="panel-head">
        <h2>{title}</h2>
        {actions && <div className="row">{actions}</div>}
      </header>
      {children}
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
