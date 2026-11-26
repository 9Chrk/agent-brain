import type { ReactNode } from "react";
import { STATE_LABEL, type Job } from "../ipc/api";
import { EMPTY } from "../help/empty";
import { Help } from "./Help";

export function Panel({ title, actions, tour, help, children }: { title: string; actions?: ReactNode; tour?: string; /** terme du glossaire (help/glossary.ts) : pose un « ? » à côté du titre */ help?: string; children: ReactNode }) {
  return (
    <section className="panel" data-tour={tour}>
      <header className="panel-head">
        <h2>
          {title}
          {help && <Help term={help} />}
        </h2>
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

/** État vide : un glyphe, une phrase qui dit quoi faire (jamais juste « rien ici »).
 *  `kind` = entrée de help/empty.ts (ce que c'est, pourquoi c'est vide, bouton vers l'action suivante). */
export function Empty({ kind, go, children }: { kind?: string; go?: (page: string) => void; children?: ReactNode }) {
  const t = kind ? EMPTY[kind] : undefined;
  return (
    <div className="empty-state">
      <span className="empty-glyph" aria-hidden="true">
        ◇
      </span>
      {t ? (
        <>
          <b>{t.title}</b>
          <span>{t.why}</span>
          {t.action && go && (
            <button className="btn btn-sm" onClick={() => go(t.action!.to)}>
              {t.action.label}
            </button>
          )}
        </>
      ) : (
        <span>{children}</span>
      )}
    </div>
  );
}
