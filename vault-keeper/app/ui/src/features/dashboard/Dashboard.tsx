import { lazy, Suspense, useCallback, useMemo, useState } from "react";
import { fmtTokens, isTauri } from "../../ipc/api";
import { MOCK_CORTEX } from "../../ipc/mock-cortex";
import { useVk } from "../../store";
import { StageBar, StateTag } from "../../components/ui";
import { Icon } from "../../components/Icon";
import type { ScreenProps } from "../../nav";
import { cortexFromVaults } from "./cortex/graph";
import "./dashboard.css";

// three.js (~600 Ko) n'est chargé qu'à l'ouverture de l'Accueil, pas au démarrage de l'app.
const Cortex = lazy(() => import("./cortex/Cortex").then((m) => ({ default: m.Cortex })));

const hhmm = (at: number) => new Date(at).toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" });

/**
 * Accueil = la scène du cortex, plein cadre (comme la maquette « Obsidian Cortex »).
 * Par-dessus, sans boîte autour du cerveau : titre et compteurs à gauche, activité à droite
 * (elle s'efface quand l'inspecteur d'une note s'ouvre), action principale en bas à gauche.
 */
export function Dashboard({ go }: ScreenProps) {
  const { jobs, feed, globalPaused, status } = useVk();
  const [inspecting, setInspecting] = useState(false);
  const [notes, setNotes] = useState<number | null>(null);
  const onInspector = useCallback((open: boolean) => setInspecting(open), []);
  const onSize = useCallback((n: number) => setNotes(n), []);

  const today = new Date().toDateString();
  const running = jobs.filter((j) => j.state === "running" || j.state === "queued").length;
  const review = jobs.filter((j) => j.state === "needs_review").length;
  const applied = jobs.filter((j) => j.state === "applied" && new Date(j.updated_at).toDateString() === today).length;
  const failed = jobs.filter((j) => j.state === "failed").length;
  const recent = jobs.slice(0, 8);

  // Données réelles dans l'app (un domaine par coffre, une note par fichier ingéré) ;
  // jeu d'exemple avec le backend simulé. Le graphe n'est reconstruit que si sa forme change.
  const vaults = status?.vaults;
  const shape = isTauri() ? JSON.stringify([vaults, jobs.map((j) => [j.id, j.vault, j.pipeline])]) : "demo";
  // eslint-disable-next-line react-hooks/exhaustive-deps
  const cortex = useMemo(() => (isTauri() ? cortexFromVaults(vaults ?? [], jobs) : MOCK_CORTEX), [shape]);
  const vaultCount = cortex.domains.length;

  const state = globalPaused ? "En pause — l'IA attend, la conversion continue." : running ? `${running} fichier(s) en route vers tes coffres` : "Au repos";

  return (
    <div className={`hm${inspecting ? " inspecting" : ""}`}>
      <Suspense fallback={<div className="cx-wait" aria-busy="true" />}>
        <Cortex data={cortex} jobs={jobs} onInspector={onInspector} onSize={onSize} reserveRight={332} reserveLeft={250} />
      </Suspense>

      <header className="hm-intro">
        <span className="hm-eyebrow">Accueil</span>
        <h1>Ton cortex</h1>
        <p>
          {notes ?? "…"} notes · {vaultCount} coffre{vaultCount > 1 ? "s" : ""}
          {cortex.demo ? " · exemple" : ""}
        </p>
      </header>

      <nav className="hm-stats" aria-label="Aujourd'hui" data-ascii-mask>
        <button className={`hm-stat${review ? " hot" : ""}`} onClick={() => go("review")}>
          <span className="hm-l">À réviser</span>
          <span className="hm-v">{review}</span>
          <span className="hm-d">{review ? "ton accord est attendu" : "rien en attente"}</span>
        </button>
        <button className="hm-stat" onClick={() => go("queue")}>
          <span className="hm-l">En cours</span>
          <span className="hm-v">{running}</span>
          <span className="hm-d">{status ? `≈ ${fmtTokens(status.pending_tokens)} tok en attente` : "…"}</span>
        </button>
        <button className="hm-stat" onClick={() => go("history")}>
          <span className="hm-l">Appliqués aujourd'hui</span>
          <span className="hm-v">{applied}</span>
          <span className={`hm-d${failed ? " down" : ""}`}>{failed ? `${failed} en échec` : "aucun échec"}</span>
        </button>
      </nav>

      <div className="hm-cta" data-ascii-mask>
        <span className={`hm-state${running ? " live" : ""}${globalPaused ? " paused" : ""}`}>
          <i aria-hidden="true" />
          {state}
        </span>
        <button className="btn btn-primary" onClick={() => go("drop")}>
          <Icon name="drop" size={15} />
          Déposer des fichiers
        </button>
      </div>

      <aside className="hm-feed" aria-label="Fil d'activité" aria-hidden={inspecting} data-ascii-mask>
        <h3>Activité</h3>
        {recent.length === 0 && (
          <p className="hm-empty">
            Rien en cours. <button className="hm-link" onClick={() => go("drop")}>Déposer un fichier</button> ou{" "}
            <button className="hm-link" onClick={() => go("watch")}>suivre un dossier</button>.
          </p>
        )}
        <ul className="hm-jobs">
          {recent.map((j) => (
            <li key={j.id}>
              <button className="hm-job" disabled={j.state !== "needs_review"} onClick={() => go("review")} tabIndex={inspecting ? -1 : 0}>
                <span className="hm-job-line">
                  <span className="hm-job-name" title={j.source.path ?? j.source.name}>
                    {j.source.name}
                  </span>
                  <StateTag job={j} />
                </span>
                <StageBar job={j} />
                {j.last_error && <span className={j.state === "failed" ? "hm-err" : "hm-note"}>{j.last_error}</span>}
              </button>
            </li>
          ))}
        </ul>
        <h3>Journal</h3>
        <ul className="hm-log">
          {feed.slice(0, 8).map((f) => (
            <li key={f.at + f.text} className={`lv-${f.level}`}>
              <time>{hhmm(f.at)}</time>
              <span>{f.text}</span>
            </li>
          ))}
          {feed.length === 0 && <li className="hm-note">Le journal se remplit au fil des événements.</li>}
        </ul>
      </aside>
    </div>
  );
}
