import { useId, useState, type ReactNode } from "react";
import { STATE_LABEL, type Job } from "../ipc/api";
import { EMPTY } from "../help/empty";
import { panelKey, usePref } from "./collapse";
import { Help } from "./Help";
import { Icon } from "./Icon";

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
  /** Bloc unique d'un écran : ni cadre ni titre visible (le titre de page suffit), seulement la barre d'outils. */
  plain?: boolean;
  /** Cible d'étape de la visite guidée (`data-tour`). */
  tour?: string;
  /** Terme du glossaire (`help/glossary.ts`) : pose un « ? » à côté du titre. */
  help?: string;
}

/**
 * Panneau. L'en-tête est un bouton qui replie / déplie le contenu ; l'état est mémorisé par id
 * (`vk.panel.<id>`). Les actions restent cliquables à part et sont masquées une fois replié.
 */
export function Panel({ title, actions, children, id, collapsible = true, defaultOpen = true, plain = false, tour, help }: PanelProps) {
  const bodyId = useId();
  const [open, setOpen] = usePref<boolean>(panelKey(id, title), defaultOpen);
  const [opening, setOpening] = useState(false);
  const isOpen = !collapsible || open;
  const toggle = () => {
    setOpening(!open);
    setOpen(!open);
  };
  if (plain)
    return (
      <section className="panel-plain" aria-label={title} data-tour={tour}>
        {(actions || help) && (
          <div className="toolbar">
            {help && <Help term={help} />}
            {actions}
          </div>
        )}
        {children}
      </section>
    );
  return (
    <section className={`panel${isOpen ? "" : " folded"}`} data-tour={tour}>
      <header className="panel-head">
        {collapsible ? (
          <h2>
            <button type="button" className="panel-toggle" aria-expanded={isOpen} aria-controls={bodyId} onClick={toggle}>
              <Icon name="chevron" size={13} className="chev" />
              {title}
            </button>
            {help && <Help term={help} />}
          </h2>
        ) : (
          <h2>
            {title}
            {help && <Help term={help} />}
          </h2>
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

export const STAGE_LABEL: Record<string, string> = {
  detect: "détection",
  convert: "conversion",
  archive: "archivage",
  redact: "masquage",
  classify: "classification",
  route: "routage",
  distill: "synthèse",
  plan: "plan d'écriture",
  review: "revue",
  apply: "écriture",
  garden: "jardinage",
};

/** Progression étape par étape (le fil d'activité montre où en est chaque job). */
export function StageBar({ job }: { job: Job }) {
  const idx = STAGES.indexOf(job.stage);
  const done = job.state === "applied";
  const label = STAGE_LABEL[job.stage] ?? job.stage;
  return (
    <div className="stagebar" title={`étape : ${label}`} aria-label={`étape ${idx + 1} sur ${STAGES.length} : ${label}`}>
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

/** Indicateur de chargement léger et non bloquant quand le contenu d'une zone manque encore. */
export function LoadingBlock({ label = "Chargement…", rows = 2 }: { label?: string; rows?: number }) {
  return (
    <div className="loading-block" role="status" aria-live="polite" aria-busy="true">
      <div className="loading-head">
        <span className="loading-dots" aria-hidden="true">
          <i />
          <i />
          <i />
        </span>
        <span>{label}</span>
      </div>
      {rows > 0 && (
        <div className="loading-lines" aria-hidden="true">
          {Array.from({ length: rows }, (_, i) => (
            <span key={i} className="skeleton loading-line" style={{ width: i === rows - 1 ? "64%" : "100%" }} />
          ))}
        </div>
      )}
    </div>
  );
}
