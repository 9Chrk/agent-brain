import { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { STATE_LABEL, fmtTokens, isTauri, type CortexGraphData } from "../../ipc/api";
import { useVk } from "../../store";
import { useNotifications } from "../notifications/NotificationsProvider";
import { headline, summarize } from "../notifications/group";
import { Icon } from "../../components/Icon";
import { Count } from "../../components/Count";
import { Decode } from "../../components/Decode";
import { NoteDrawer, type NoteTarget } from "../../components/NoteDrawer";
import { STAGE_LABEL } from "../../components/ui";
import type { ScreenProps } from "../../nav";
import { cortexFromVaults, type CortexData } from "./cortex/graph";
import type { CortexHandle } from "./cortex/Cortex";
import { DOTS, activityOrder, isInProgress, litDots, toneOf } from "./activity";
import "./dashboard.css";

// three.js (~600 Ko) n'est chargé qu'à l'ouverture de l'Accueil, pas au démarrage de l'app.
const Cortex = lazy(() => import("./cortex/Cortex").then((m) => ({ default: m.Cortex })));

const hhmm = (at: number) => new Date(at).toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" });

/**
 * Accueil = la scène du cortex, plein cadre (comme la maquette « Obsidian Cortex »).
 * Par-dessus, sans boîte autour du cerveau : titre et compteurs à gauche, activité à droite
 * (elle s'efface quand l'inspecteur d'une note s'ouvre), action principale en bas à gauche.
 */
export function Dashboard({ go, active = true, visitKey }: ScreenProps) {
  const { b, jobs, feed, globalPaused, status, thermal, toast, refresh } = useVk();
  const { failures, failureGroups, openCenter } = useNotifications();
  const [inspecting, setInspecting] = useState(false);
  const [feedOpen, setFeedOpen] = useState(false);
  const [notes, setNotes] = useState<number | null>(null);
  const [graphResult, setGraphResult] = useState<{ vaults: string; data: CortexGraphData | null; stale: boolean } | null>(null);
  const [devMockCortex, setDevMockCortex] = useState<CortexData | null>(null);
  const [previewNote, setPreviewNote] = useState<NoteTarget | null>(null);
  const onInspector = useCallback((open: boolean) => setInspecting(open), []);
  const onSize = useCallback((n: number) => setNotes(n), []);
  const cx = useRef<CortexHandle | null>(null);

  const today = new Date().toDateString();
  const activeRunning = status ? (status.counts.running ?? 0) : jobs.filter((j) => j.state === "running").length;
  const activeQueued = status ? (status.counts.queued ?? 0) : jobs.filter((j) => j.state === "queued").length;
  const running = activeRunning + activeQueued;
  const review = status ? (status.counts.needs_review ?? 0) : jobs.filter((j) => j.state === "needs_review").length;
  const applied = jobs.filter((j) => j.state === "applied" && new Date(j.updated_at).toDateString() === today).length;
  const appliedTotal = status ? (status.counts.applied ?? applied) : applied;
  const failed = failures; // compteur serveur (`failed_open`) affiné par le centre de notifications
  const recent = activityOrder(jobs.filter((j) => isInProgress(j.state)).slice(0, 8));
  const scopedPauses = (status?.paused ?? []).filter((p) => p.scope !== "global");
  const workerError = status?.worker_error ?? null;
  const watcherErrors = Object.entries(status?.watcher_errors ?? {}).filter(
    (entry): entry is [string, string] => typeof entry[1] === "string" && entry[1].length > 0,
  );
  const auditErrors = status?.audit_errors ?? 0;
  const toolMissing = status?.tool_missing ?? 0;
  const thermalInfo = thermal ?? (status as (typeof status & { thermal?: typeof thermal }) | null)?.thermal ?? null;
  const thermalRegime = thermalInfo?.regime;
  const thermalThrottled = thermalRegime === "paused" || thermalRegime === "minimal" || thermalRegime === "reduced";

  // En mode navigateur dev hors Tauri, charge le jeu de démo 3D à la demande (exclu du bundle prod).
  useEffect(() => {
    if (import.meta.env.DEV && !isTauri()) {
      let alive = true;
      import("../../ipc/mock-cortex").then((m) => {
        if (alive) setDevMockCortex(m.MOCK_CORTEX);
      });
      return () => {
        alive = false;
      };
    }
  }, []);

  const vaults = status?.vaults;
  const vaultSig = JSON.stringify(vaults ?? []);
  const requestGraph = useRef<((vaults: string) => void) | null>(null);

  useEffect(() => {
    if (!b) return;
    let stopped = false;
    let inFlight = false;
    let first = true;
    let timer: number | undefined;
    let queuedVaults: string | undefined;

    const load = async () => {
      const requestedVaults = queuedVaults;
      timer = undefined;
      if (requestedVaults === undefined || stopped) return;
      queuedVaults = undefined;
      inFlight = true;
      try {
        const data = await b.cortexGraph(260);
        if (!stopped) {
          setGraphResult((old) => {
            if (old?.vaults === requestedVaults && JSON.stringify(old.data) === JSON.stringify(data)) {
              return old.stale ? { ...old, stale: false } : old;
            }
            return { vaults: requestedVaults, data, stale: false };
          });
        }
      } catch {
        if (!stopped) {
          setGraphResult((old) => ({
            vaults: requestedVaults,
            data: old?.vaults === requestedVaults ? old.data : null,
            stale: true,
          }));
        }
      } finally {
        inFlight = false;
        if (!stopped && queuedVaults !== undefined) timer = window.setTimeout(load, 1200);
      }
    };

    // Une seule lecture à la fois. Une rafale est fusionnée dans le prochain cycle,
    // sans repousser l'échéance à chaque job appliqué.
    requestGraph.current = (requestedVaults) => {
      queuedVaults = requestedVaults;
      if (inFlight || timer !== undefined) return;
      if (first) {
        first = false;
        void load();
      } else timer = window.setTimeout(load, 1200);
    };
    return () => {
      stopped = true;
      requestGraph.current = null;
      window.clearTimeout(timer);
    };
  }, [b]);

  useEffect(() => {
    requestGraph.current?.(vaultSig);
  }, [b, vaultSig, appliedTotal]);

  // Un changement de profil ne doit pas remettre à l'écran les notes d'un coffre retiré.
  const matchingGraph = graphResult?.vaults === vaultSig ? graphResult : null;
  const realGraph = matchingGraph?.data ?? null;
  const hasReal = Boolean(realGraph?.nodes.length);
  const fallbackJobs = hasReal || devMockCortex ? null : jobs;
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const cortex = useMemo(() => devMockCortex ?? cortexFromVaults(vaults ?? [], fallbackJobs ?? []), [vaultSig, devMockCortex, fallbackJobs]);
  const vaultCount = realGraph?.vaults.length ?? cortex.domains.length;
  const noteCount = realGraph?.total_notes ?? notes;

  const onOpenNote = useCallback(
    (vault: string, path: string) => {
      b?.openNote(vault, path).catch((e) => toast(String(e), "error"));
    },
    [b, toast],
  );
  const onPreviewNote = useCallback((vault: string, path: string, title: string) => {
    setPreviewNote({ vault, path, title });
  }, []);
  const onReviewJob = useCallback((jobId: string) => go("review", { jobId }), [go]);
  const onRetryJob = useCallback(
    (jobId: string) => {
      b?.retry(jobId)
        .then(() => {
          toast("Fichier relancé.", "ok");
          refresh();
        })
        .catch((e) => toast(String(e), "error"));
    },
    [b, toast, refresh],
  );

  const state = workerError
    ? "Moteur en erreur — traitement interrompu"
    : globalPaused
      ? "En pause — l'IA attend, la conversion continue."
      : thermalRegime === "paused"
        ? "Pause thermique — traitement suspendu"
        : scopedPauses.length
          ? `${scopedPauses.length} pause(s) ciblée(s) active(s)`
          : running
            ? `${running} fichier(s) en route vers tes coffres`
            : thermalThrottled
              ? `Au repos · régime thermique ${thermalRegime === "minimal" ? "minimal" : "réduit"}`
              : "Au repos";

  const resumeScope = (scope: (typeof scopedPauses)[number]) =>
    b
      ?.setPause(scope, false)
      .then(() => refresh())
      .catch((e) => toast(String(e), "error"));

  const alertCount =
    (workerError ? 1 : 0) +
    watcherErrors.length +
    (auditErrors > 0 ? 1 : 0) +
    (toolMissing > 0 ? 1 : 0) +
    (thermalThrottled ? 1 : 0);

  return (
    <div className={`hm${inspecting ? " inspecting" : ""}`}>
      <Suspense fallback={<div className="cx-wait" aria-busy="true" />}>
        <Cortex
          data={cortex}
          realGraph={realGraph}
          jobs={jobs}
          active={active}
          onInspector={onInspector}
          onSize={onSize}
          onOpenNote={onOpenNote}
          onPreviewNote={onPreviewNote}
          onReviewJob={onReviewJob}
          onRetryJob={onRetryJob}
          reserveRight={332}
          reserveLeft={250}
          handle={cx}
        />
      </Suspense>

      <header className="hm-intro">
        <span className="hm-eyebrow">{active ? <Decode text="Accueil" trigger={visitKey} /> : "Accueil"}</span>
        {active ? (
          <h1 className="hm-title">
            <Decode text="Ton cortex" trigger={visitKey} />
          </h1>
        ) : (
          <span className="hm-title" aria-hidden="true">
            Ton cortex
          </span>
        )}
        <p>
          {noteCount ?? "…"} notes · {vaultCount} coffre{vaultCount > 1 ? "s" : ""}
          {!hasReal && cortex.demo ? " · exemple" : ""}
        </p>
        {matchingGraph?.stale && (
          <p role="status">{realGraph ? "Graphe non actualisé." : "Graphe des notes indisponible."}</p>
        )}
      </header>

      <nav className="hm-stats" aria-label="Aujourd'hui" data-ascii-mask data-tour="home-stats">
        <button className={`hm-stat${review ? " hot" : ""}`} onClick={() => go("review")}>
          <span className="hm-l">À réviser</span>
          <span className="hm-v"><Count value={review} /></span>
          <span className="hm-d">{review ? "ton accord est attendu" : "rien en attente"}</span>
        </button>
        <button className="hm-stat" onClick={() => go("queue")}>
          <span className="hm-l">En cours</span>
          <span className="hm-v"><Count value={running} /></span>
          <span className="hm-d">
            {status
              ? `${activeRunning} actif · ${activeQueued} en file · ≈ ${fmtTokens(status.pending_tokens)} tok`
              : "…"}
          </span>
        </button>
        <div className="hm-stat-wrap">
          <button className="hm-stat" onClick={() => go("history")}>
            <span className="hm-l">Appliqués aujourd'hui</span>
            <span className="hm-v"><Count value={applied} /></span>
          </button>
          <span className={`hm-stat-sub${failed ? " down" : ""}`}>
            {failed ? (
              <button type="button" className="hm-statbtn" onClick={() => openCenter(undefined, "error")}>
                {failed} en échec
              </button>
            ) : "aucun échec"}
          </span>
        </div>
      </nav>

      <div className="hm-cta" data-ascii-mask>
        <span className={`hm-state${running && !workerError ? " live" : ""}${globalPaused || scopedPauses.length || workerError || thermalThrottled ? " paused" : ""}`}>
          <i aria-hidden="true" />
          {state}
        </span>
        {scopedPauses.length > 0 && (
          <div className="hm-pauses">
            {scopedPauses.map((p) => {
              const label = p.scope === "source" ? `source « ${p.id} »` : `modèle « ${p.id} »`;
              return (
                <button key={`${p.scope}:${p.id}`} className="hm-pause-pill" onClick={() => resumeScope(p)}>
                  {label} en pause · <u>Reprendre</u>
                </button>
              );
            })}
          </div>
        )}
        <button className="btn btn-primary" onClick={() => go("drop")}>
          <Icon name="drop" size={15} />
          Déposer des fichiers
        </button>
      </div>

      <button
        type="button"
        className="btn btn-sm hm-feed-toggle"
        aria-expanded={feedOpen}
        onClick={() => setFeedOpen((v) => !v)}
      >
        Activité{running + failed + alertCount > 0 ? ` (${running + failed + alertCount})` : ""}
      </button>

      <aside className={`hm-feed${feedOpen ? " open" : ""}`} aria-label="Fil d'activité" aria-hidden={inspecting} data-ascii-mask>
        <header className="hm-feed-head">
          <h3>Activité</h3>
          <span className={`hm-live${running && !workerError ? " on" : ""}`}>
            <i aria-hidden="true" />
            {workerError ? "erreur moteur" : running ? `${running} en route` : "au repos"}
          </span>
        </header>
        {workerError && (
          <div className="callout warn" role="alert" style={{ marginBottom: 10 }}>
            <p>
              <b>Erreur du moteur :</b> {workerError}
            </p>
            <div className="row" style={{ marginTop: 6, gap: 6 }}>
              <button type="button" className="btn btn-sm" tabIndex={inspecting ? -1 : 0} onClick={() => void refresh()}>
                Rafraîchir
              </button>
              <button type="button" className="btn btn-sm btn-ghost" tabIndex={inspecting ? -1 : 0} onClick={() => go("queue")}>
                Voir la file ›
              </button>
            </div>
          </div>
        )}
        {watcherErrors.length > 0 && (
          <div className="callout warn" role="alert" style={{ marginBottom: 10 }}>
            <p>
              <b>Surveillance de dossiers ({watcherErrors.length})</b>
            </p>
            <ul style={{ margin: "4px 0 6px", paddingLeft: 16 }}>
              {watcherErrors.map(([watcherId, message]) => (
                <li key={watcherId}>
                  <code>{watcherId}</code> : {message}
                </li>
              ))}
            </ul>
            <button type="button" className="btn btn-sm btn-ghost" tabIndex={inspecting ? -1 : 0} onClick={() => go("watch")}>
              Gérer les sources ›
            </button>
          </div>
        )}
        {auditErrors > 0 && (
          <div className="callout warn" role="alert" style={{ marginBottom: 10 }}>
            <p>
              <b>Journal d'audit réseau :</b> {auditErrors} erreur{auditErrors > 1 ? "s" : ""} d'écriture.
            </p>
            <button type="button" className="btn btn-sm btn-ghost" tabIndex={inspecting ? -1 : 0} onClick={() => go("audit")}>
              Ouvrir Sécurité ›
            </button>
          </div>
        )}
        {toolMissing > 0 && (
          <div className="callout warn" role="status" style={{ marginBottom: 10 }}>
            <p>
              <b>Outil local manquant :</b> {toolMissing} fichier{toolMissing > 1 ? "s" : ""} ignoré{toolMissing > 1 ? "s" : ""} (OCR / audio).
            </p>
            <button type="button" className="btn btn-sm btn-ghost" tabIndex={inspecting ? -1 : 0} onClick={() => go("history")}>
              Voir les ignorés ›
            </button>
          </div>
        )}
        {thermalThrottled && (
          <div className="callout warn" role="status" style={{ marginBottom: 10 }}>
            <p>
              <b>
                {thermalRegime === "paused"
                  ? "Pause thermique"
                  : thermalRegime === "minimal"
                    ? "Régime thermique minimal"
                    : "Régime thermique réduit"}
              </b>
              {thermalInfo?.reason ? ` — ${thermalInfo.reason}` : ""}
            </p>
            <button type="button" className="btn btn-sm btn-ghost" tabIndex={inspecting ? -1 : 0} onClick={() => go("machine")}>
              Réglages Machine ›
            </button>
          </div>
        )}
        {failed > 0 && (
          <button className="hm-fail" onClick={() => openCenter(undefined, "error")} tabIndex={inspecting ? -1 : 0}>
            <span className="hm-fail-head"><span aria-hidden="true">⨯</span> {headline(failed)}</span>
            <span className="hm-fail-go">voir ›</span>
            <span className="hm-fail-sum">{summarize(failureGroups)}</span>
          </button>
        )}
        {recent.length === 0 ? (
          <p className="hm-empty">
            Rien en cours. <button className="hm-link" onClick={() => go("drop")}>Déposer un fichier</button> ou{" "}
            <button className="hm-link" onClick={() => go("watch")}>suivre un dossier</button>.
          </p>
        ) : (
          // une ligne = un nœud du cortex : survol → onde sur sa note, clic → mise au point (ou revue si elle t'attend)
          <ol className="hm-trail">
            {recent.map((j) => {
              const tone = toneOf(j.state);
              const lit = litDots(j);
              const isRev = j.state === "needs_review";
              return (
                <li key={j.id} className={`hm-node t-${tone}`}>
                  <button
                    className="hm-node-btn"
                    tabIndex={inspecting ? -1 : 0}
                    onMouseEnter={() => cx.current?.pulseJob(j)}
                    onFocus={() => cx.current?.pulseJob(j)}
                    onClick={() => (isRev ? go("review", { jobId: j.id }) : cx.current?.focusJob(j))}
                    title={isRev ? "Ouvrir la revue de cette fiche" : "Voir sa note dans le cortex"}
                  >
                    <span className="hm-dot" aria-hidden="true" />
                    <span className="hm-node-main">
                      <span className="hm-node-line">
                        <span className="hm-node-name" title={j.source.path ?? j.source.name}>
                          {j.source.name}
                        </span>
                        {isRev && (
                          <span className="hm-go">
                            Réviser <Icon name="chevron" size={11} className="ico-next" />
                          </span>
                        )}
                      </span>
                      <span className="hm-node-meta">
                        <b>{STATE_LABEL[j.state]}</b>
                        {j.vault ? ` · ${j.vault}` : ""}
                        {tone === "live" ? ` · ${STAGE_LABEL[j.stage] ?? j.stage}` : ""}
                      </span>
                      <span className="hm-dots" aria-hidden="true">
                        {Array.from({ length: DOTS }, (_, k) => (
                          <i key={k} className={k < lit ? (k === lit - 1 && tone === "live" ? "cur" : "on") : ""} />
                        ))}
                      </span>
                      {j.last_error && <span className="hm-note">{j.last_error}</span>}
                    </span>
                  </button>
                </li>
              );
            })}
          </ol>
        )}
        <header className="hm-feed-head">
          <h3>Journal</h3>
        </header>
        <ol className="hm-log">
          {feed.filter((f) => f.level !== "error").slice(0, 8).map((f, i) => (
            <li key={f.at + f.text} className={`lv-${f.level}`} style={{ opacity: Math.max(0.35, 1 - i * 0.09) }}>
              <time>{hhmm(f.at)}</time>
              <span>{f.text}</span>
            </li>
          ))}
          {feed.length === 0 && <li className="hm-note">Le journal se remplit au fil des événements.</li>}
        </ol>
      </aside>
      <NoteDrawer note={previewNote} onClose={() => setPreviewNote(null)} onNavigate={setPreviewNote} />
    </div>
  );
}
