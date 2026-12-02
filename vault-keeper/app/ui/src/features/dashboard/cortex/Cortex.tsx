import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type MutableRefObject } from "react";
import type { CortexGraphData, Job } from "../../../ipc/api";
import { buildDust, type DustCloud } from "./anatomy";
import { buildGraph, buildGraphFromReal, cortexActivity, nodeForJob, snapshot, sparkPaths, sparks, type CortexData } from "./graph";
import { createCortex, type CortexEngine, type CortexMode, type CortexView, type Overlay } from "./engine";
import "./cortex.css";

// Le nuage (~15 000 points) ne dépend de rien : calculé une fois par session.
let dustCache: DustCloud | null = null;
const dust = () => (dustCache ??= buildDust());
// Dernier point de vue caméra : conservé même si le composant était démonté.
let savedView: CortexView | undefined;

const MODES: { id: CortexMode; label: string }[] = [
  { id: "cortex", label: "Cortex" },
  { id: "graphe", label: "Graphe" },
  { id: "isolation", label: "Isolé" },
];

const INSPECTOR_W = 348;

/** Ce que l'hôte peut demander au cortex (le fil d'activité de l'Accueil s'en sert). */
export interface CortexHandle {
  /** Onde douce depuis la note d'un job (survol d'une ligne d'activité). */
  pulseJob(job: Job): void;
  /** Met la note d'un job au point (clic sur une ligne d'activité). */
  focusJob(job: Job): void;
}

/** Cerveau 3D des coffres (Option A : vraies notes, vrais wikilinks, inspecteur actionnable). */
export function Cortex({
  data,
  realGraph,
  jobs,
  active = true,
  onInspector,
  onSize,
  onOpenNote,
  onPreviewNote,
  onReviewJob,
  onRetryJob,
  reserveRight = 0,
  reserveLeft = 0,
  handle,
}: {
  data: CortexData;
  realGraph?: CortexGraphData | null;
  jobs: Job[];
  active?: boolean;
  handle?: MutableRefObject<CortexHandle | null>;
  onInspector?: (open: boolean) => void;
  onSize?: (notes: number) => void;
  onOpenNote?: (vault: string, path: string) => void;
  onPreviewNote?: (vault: string, path: string, title: string) => void;
  onReviewJob?: (jobId: string) => void;
  onRetryJob?: (jobId: string) => void;
  /** largeurs occupées par les panneaux de l'hôte : le cerveau se cadre entre les deux */
  reserveRight?: number;
  reserveLeft?: number;
}) {
  const graph = useMemo(
    () => (realGraph && realGraph.nodes.length > 0 ? buildGraphFromReal(realGraph, []) : buildGraph(data)),
    [realGraph, data],
  );
  const host = useRef<HTMLDivElement>(null);
  const r = {
    crosshair: useRef<SVGGElement>(null),
    chLeft: useRef<SVGLineElement>(null),
    chRight: useRef<SVGLineElement>(null),
    chTop: useRef<SVGLineElement>(null),
    chBottom: useRef<SVGLineElement>(null),
    reticle: useRef<SVGGElement>(null),
    connectors: useRef<SVGGElement>(null),
    ghostCircles: useRef<SVGGElement>(null),
    hoverRing: useRef<SVGGElement>(null),
    hoverCircle: useRef<SVGCircleElement>(null),
    primaryTag: useRef<HTMLButtonElement>(null),
    neighborLayer: useRef<HTMLDivElement>(null),
    ghostLayer: useRef<HTMLDivElement>(null),
    hoverTag: useRef<HTMLDivElement>(null),
  };
  const rings = useRef<SVGCircleElement[]>([]);
  const engine = useRef<CortexEngine | null>(null);
  const view = useRef<CortexView | undefined>(savedView);
  const activeRef = useRef(active);
  activeRef.current = active;
  const [focusId, setFocusId] = useState<string | undefined>(undefined);
  const selectedNode = graph.nodes.find((node) => node.id === focusId) ?? graph.nodes[graph.focus];
  const selectedIndex = useRef(graph.focus);
  selectedIndex.current = selectedNode?.index ?? graph.focus;
  const selectFocus = useCallback((index: number) => setFocusId(graph.nodes[index]?.id), [graph]);
  const [inspector, setInspector] = useState(false);
  const inspectorRef = useRef(false);
  inspectorRef.current = inspector;
  const reserveRef = useRef(reserveRight);
  reserveRef.current = reserveRight;
  const leftRef = useRef(reserveLeft);
  leftRef.current = reserveLeft;
  // l'ouverture de l'inspecteur recadre le cerveau : relancer une image
  useEffect(() => engine.current?.kick(), [inspector]);
  // pause/reprise synchrone avant peinture : aucun saut de position au retour sur Accueil
  useLayoutEffect(() => {
    engine.current?.setActive(active);
  }, [active]);
  const [mode, setMode] = useState<CortexMode>("cortex");
  const [crosshair, setCrosshair] = useState(true);
  const [rotate, setRotate] = useState(() => !window.matchMedia?.("(prefers-reduced-motion: reduce)").matches);
  const [failed, setFailed] = useState(false);
  const settings = useRef({ mode, crosshair, rotate });
  settings.current = { mode, crosshair, rotate };
  const prev = useRef<Map<string, string> | null>(null);

  useEffect(() => onInspector?.(inspector), [inspector, onInspector]);
  useEffect(() => onSize?.(graph.nodes.length), [graph, onSize]);

  useEffect(() => {
    const el = host.current;
    if (!el) return;
    const reduced = window.matchMedia("(prefers-reduced-motion: reduce)");
    const ov: Overlay = {
      crosshair: r.crosshair.current!,
      chLeft: r.chLeft.current!,
      chRight: r.chRight.current!,
      chTop: r.chTop.current!,
      chBottom: r.chBottom.current!,
      reticle: r.reticle.current!,
      rings: rings.current,
      connectors: r.connectors.current!,
      ghostCircles: r.ghostCircles.current!,
      hoverRing: r.hoverRing.current!,
      hoverCircle: r.hoverCircle.current!,
      primaryTag: r.primaryTag.current!,
      neighborLayer: r.neighborLayer.current!,
      ghostLayer: r.ghostLayer.current!,
      hoverTag: r.hoverTag.current!,
    };
    let e: CortexEngine;
    try {
      e = createCortex(el, graph, dust(), ov, {
        reducedMotion: reduced.matches,
        active: activeRef.current,
        view: view.current,
        focus: selectedIndex.current,
        settings: settings.current,
        onFocus: selectFocus,
        onToggleInspector: () => setInspector((o) => !o),
        rightInset: () => (inspectorRef.current ? INSPECTOR_W + 16 : reserveRef.current),
        leftInset: () => leftRef.current,
      });
    } catch (err) {
      console.error("Cortex : WebGL indisponible", err);
      setFailed(true);
      return;
    }
    engine.current = e;
    setFailed(false);
    const onReduced = () => {
      e.setReducedMotion(reduced.matches);
      e.setAutoRotate(!reduced.matches);
      setRotate(!reduced.matches);
    };
    reduced.addEventListener("change", onReduced);
    return () => {
      reduced.removeEventListener("change", onReduced);
      const v = e.getView();
      view.current = v;
      savedView = v;
      e.dispose();
      engine.current = null;
    };
    // les refs sont stables ; on ne recrée la scène que si le graphe change
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [graph]);

  // Un job qui avance allume sa note ; un job appliqué fait une onde plus visible.
  useEffect(() => {
    const e = engine.current;
    if (prev.current && e) {
      const byId = new Map(jobs.map((j) => [j.id, j]));
      for (const s of sparks(prev.current, jobs).slice(0, 6)) {
        const j = byId.get(s.id);
        if (j) e.impulse(nodeForJob(graph, j), s.kind !== "applied");
      }
    }
    prev.current = snapshot(jobs);
  }, [jobs, graph]);

  const node = selectedNode ?? graph.nodes[0];
  const spark = useMemo(() => {
    if (!inspector || !node) return sparkPaths([]);
    return sparkPaths(realGraph ? cortexActivity(realGraph, node, jobs) : node.spark);
  }, [inspector, node, realGraph, jobs]);
  const neighbors = useMemo(
    () => (node ? Array.from(node.neighbors, (i) => graph.nodes[i]).sort((a, b) => Number(b.isHub) - Number(a.isHub)) : []),
    [graph, node],
  );
  const goTo = (i: number) => {
    engine.current?.focus(i, true);
    selectFocus(i);
  };

  useEffect(() => {
    if (!handle) return;
    handle.current = {
      pulseJob: (j) => engine.current?.impulse(nodeForJob(graph, j), true),
      focusJob: (j) => {
        const i = nodeForJob(graph, j);
        engine.current?.focus(i, true);
        selectFocus(i);
      },
    };
    return () => {
      handle.current = null;
    };
  }, [handle, graph, selectFocus]);

  useEffect(() => {
    if (!inspector || !active) return;
    const onEsc = (ev: KeyboardEvent) => {
      if (ev.key === "Escape") setInspector(false);
    };
    window.addEventListener("keydown", onEsc);
    return () => window.removeEventListener("keydown", onEsc);
  }, [inspector, active]);

  const onKey = (ev: React.KeyboardEvent) => {
    if (ev.target !== ev.currentTarget) return;
    const e = engine.current;
    if (!e) return;
    const k = ev.key.toLowerCase();
    if (k === "i") setInspector((o) => !o);
    else if (k === "escape") setInspector(false);
    else if (k === "r") e.resetView();
    else if (k === " ") {
      ev.preventDefault();
      setRotate((o) => {
        e.setAutoRotate(!o);
        return !o;
      });
    } else if (k === "arrowright" || k === "arrowleft") {
      // parcourt les voisins du nœud focal
      const list = neighbors.map((n) => n.index);
      if (list.length) goTo(list[k === "arrowright" ? 0 : list.length - 1]);
    } else return;
    ev.preventDefault();
  };

  if (failed || graph.nodes.length === 0) {
    return (
      <div className="cx cx-empty" role="img" aria-label="Cortex indisponible">
        <span>{failed ? "Le cerveau 3D a besoin de WebGL, indisponible ici." : "Aucun coffre pour l'instant."}</span>
      </div>
    );
  }

  return (
    <div
      className={`cx ${inspector ? "inspecting" : ""}`}
      tabIndex={0}
      onKeyDown={onKey}
      aria-label={`Cortex de tes coffres : ${graph.nodes.length} notes. Note focale : ${node?.label}. I ouvre le détail, flèches pour passer aux voisins, R recentre, Espace met la rotation en pause.`}
    >
      <div ref={host} className="cx-stage" />

      <svg className="cx-svg" aria-hidden="true">
        <defs>
          <filter id="cxGlow" x="-120%" y="-120%" width="340%" height="340%">
            <feGaussianBlur stdDeviation="2.6" result="blur" />
            <feMerge>
              <feMergeNode in="blur" />
              <feMergeNode in="SourceGraphic" />
            </feMerge>
          </filter>
        </defs>
        <g ref={r.crosshair} stroke="rgba(139, 124, 255, 0.24)" strokeWidth="0.75">
          <line ref={r.chLeft} />
          <line ref={r.chRight} />
          <line ref={r.chTop} />
          <line ref={r.chBottom} />
        </g>
        <g ref={r.ghostCircles} />
        <g ref={r.connectors} />
        <g ref={r.hoverRing} opacity="0">
          <circle ref={r.hoverCircle} r="9.5" fill="none" stroke="rgba(220, 226, 238, 0.55)" strokeWidth="0.9" />
        </g>
        <g ref={r.reticle}>
          {[
            { r: 30, fill: "none", stroke: "rgba(139, 124, 255, 0.30)", w: 0.85 },
            { r: 18, fill: "none", stroke: "rgba(165, 152, 255, 0.88)", w: 1.25 },
            { r: 8.2, fill: "rgba(6, 7, 10, 0.90)", stroke: "rgba(255, 255, 255, 0.14)", w: 0.75 },
          ].map((c, i) => (
            <circle key={i} ref={(el) => void (el && (rings.current[i] = el))} r={c.r} fill={c.fill} stroke={c.stroke} strokeWidth={c.w} />
          ))}
          <circle ref={(el) => void (el && (rings.current[3] = el))} r="4.5" fill="#ffffff" filter="url(#cxGlow)" />
        </g>
      </svg>

      <div className="cx-labels">
        <div ref={r.ghostLayer} />
        <div ref={r.neighborLayer} />
        <button ref={r.primaryTag} type="button" className="cx-primary" title="Détail de la note (I)" onClick={() => setInspector((o) => !o)}>
          <span>{node?.label}</span>
          <span className="cx-sep">/</span>
          <span className="cx-open">{inspector ? "FERMER" : "OUVRIR"}</span>
        </button>
      </div>
      <div ref={r.hoverTag} className="cx-hover" />

      <aside className="cx-inspector cx-panel" data-ascii-mask aria-label="Détail de la note" aria-hidden={!inspector} style={{ width: INSPECTOR_W }}>
        {inspector && node && (() => {
          const matchesNode = (j: Job) =>
            nodeForJob(graph, j) === node.index ||
            (!!node.vaultId && j.vault === node.vaultId && !!node.notePath && j.source.name === node.notePath.split("/").pop());
          const reviewJob = jobs.find((j) => j.state === "needs_review" && matchesNode(j));
          const failedJob = jobs.find((j) => j.state === "failed" && matchesNode(j));
          const canOpen = Boolean(node.vaultId && node.notePath);
          const hasActions =
            (canOpen && (onPreviewNote || onOpenNote)) ||
            Boolean(reviewJob && onReviewJob) ||
            Boolean(failedJob && onRetryJob);
          return (
            <>
              <header className="cx-insp-head">
                <div className="cx-min">
                  <div className="cx-domain">
                    <span className="cx-dot" />
                    {node.domainName}
                    {node.folder && node.folder !== "Racine" ? ` · ${node.folder}` : ""}
                  </div>
                  <h2>{node.label}</h2>
                </div>
                <button type="button" className="cx-close" aria-label="Fermer le détail" tabIndex={inspector ? 0 : -1} onClick={() => setInspector(false)}>
                  ×
                </button>
              </header>
              {hasActions && (
                <div className="cx-actions">
                  {canOpen && onPreviewNote && (
                    <button
                      type="button"
                      className="cx-act primary"
                      tabIndex={inspector ? 0 : -1}
                      onClick={() => onPreviewNote(node.vaultId!, node.notePath!, node.label)}
                    >
                      Aperçu
                    </button>
                  )}
                  {canOpen && onOpenNote && (
                    <button
                      type="button"
                      className="cx-act"
                      tabIndex={inspector ? 0 : -1}
                      onClick={() => onOpenNote(node.vaultId!, node.notePath!)}
                    >
                      Obsidian
                    </button>
                  )}
                  {reviewJob && onReviewJob && (
                    <button
                      type="button"
                      className="cx-act primary"
                      tabIndex={inspector ? 0 : -1}
                      onClick={() => onReviewJob(reviewJob.id)}
                    >
                      Réviser
                    </button>
                  )}
                  {failedJob && onRetryJob && (
                    <button
                      type="button"
                      className="cx-act warn"
                      tabIndex={inspector ? 0 : -1}
                      onClick={() => onRetryJob(failedJob.id)}
                    >
                      Relancer
                    </button>
                  )}
                </div>
              )}
              <div className="cx-scroll">
                <section>
                  <h3>Extrait</h3>
                  <p className="cx-excerpt">{node.excerpt}</p>
                </section>
                <div className="cx-meta">
                  <div>
                    <span>Coffre</span>
                    <b>{node.domainName}</b>
                  </div>
                  <div>
                    <span>Wikilinks (in / out)</span>
                    <b>
                      {node.inCount} / {node.outCount}
                    </b>
                  </div>
                  <div>
                    <span>{node.real ? "Volume" : "Région corticale"}</span>
                    <b className="cx-ui">{node.real && typeof node.words === "number" ? `${node.words} mots` : node.regionLabel}</b>
                  </div>
                  <div>
                    <span>{node.real ? "Modifiée" : "Dernière sync"}</span>
                    <b>{node.sync}</b>
                  </div>
                </div>
                {node.tags.length > 0 && (
                  <section>
                    <h3>Tags</h3>
                    <div className="cx-tags">
                      {node.tags.map((t) => (
                        <span key={t}>{t}</span>
                      ))}
                    </div>
                  </section>
                )}
                <section className="cx-rule">
                  <h3>
                    Activité · 14 jours <em>{node.edits}</em>
                  </h3>
                <svg className="cx-spark" viewBox="0 0 280 44" preserveAspectRatio="none" aria-hidden="true">
                  <defs>
                    <linearGradient id="cxSparkFill" x1="0" y1="0" x2="0" y2="1">
                      <stop offset="0%" stopColor="#a598ff" stopOpacity="0.24" />
                      <stop offset="100%" stopColor="#a598ff" stopOpacity="0" />
                    </linearGradient>
                  </defs>
                  <path d={spark.area} fill="url(#cxSparkFill)" />
                  <path d={spark.line} fill="none" stroke="#a598ff" strokeWidth="1.25" strokeLinecap="round" strokeLinejoin="round" />
                </svg>
              </section>
              <section className="cx-rule">
                <h3>
                  Voisins connectés <em>{neighbors.length}</em>
                </h3>
                <ul className="cx-neighbors">
                  {neighbors.map((n) => (
                    <li key={n.index}>
                      <button type="button" tabIndex={inspector ? 0 : -1} onClick={() => goTo(n.index)}>
                        <span className={`cx-dot ${n.isHub ? "" : "sat"}`} />
                        <span className="cx-nb-label">{n.label}</span>
                        <span className="cx-nb-dom">{n.domainName.split(" ")[0]}</span>
                      </button>
                    </li>
                  ))}
                </ul>
              </section>
              </div>
            </>
          );
        })()}
      </aside>

      <div className="cx-dock cx-panel" data-ascii-mask>
        <div className="cx-seg" role="tablist" aria-label="Mode de visualisation">
          {MODES.map((m) => (
            <button
              key={m.id}
              type="button"
              role="tab"
              aria-selected={mode === m.id}
              className={mode === m.id ? "active" : ""}
              onClick={() => {
                setMode(m.id);
                engine.current?.setMode(m.id);
              }}
            >
              {m.label}
            </button>
          ))}
        </div>
        <span className="cx-divider" />
        <button type="button" className="cx-btn" title="Propager une onde depuis la note focale" onClick={() => engine.current?.impulse()}>
          <svg viewBox="0 0 18 18" fill="none" stroke="currentColor" strokeWidth="1.45" strokeLinecap="round" aria-hidden="true">
            <circle cx="9" cy="9" r="2.1" fill="currentColor" stroke="none" />
            <circle cx="9" cy="9" r="5.2" strokeOpacity="0.7" />
            <circle cx="9" cy="9" r="7.8" strokeOpacity="0.32" />
          </svg>
          Impulsion
        </button>
        <button
          type="button"
          className={`cx-btn icon ${crosshair ? "on" : ""}`}
          aria-pressed={crosshair}
          title="Afficher / masquer le réticule"
          onClick={() => {
            engine.current?.setCrosshair(!crosshair);
            setCrosshair(!crosshair);
          }}
        >
          <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" aria-hidden="true">
            <circle cx="10" cy="10" r="4.2" />
            <path d="M10 2.5V5.2M10 14.8V17.5M2.5 10H5.2M14.8 10H17.5" />
          </svg>
        </button>
        <button
          type="button"
          className={`cx-btn icon ${rotate ? "on" : ""}`}
          aria-pressed={rotate}
          title="Rotation automatique (Espace)"
          onClick={() => {
            engine.current?.setAutoRotate(!rotate);
            setRotate(!rotate);
          }}
        >
          <svg viewBox="0 0 20 20" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" aria-hidden="true">
            <path d="M15.5 7.5A6 6 0 1 0 16 12" />
            <path d="M16 3.5V7.5H12" />
          </svg>
        </button>
      </div>
    </div>
  );
}
