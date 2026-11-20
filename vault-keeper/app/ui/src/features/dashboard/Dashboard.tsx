import { useEffect, useState } from "react";
import { isTauri } from "../../ipc/api";
import { useVk } from "../../store";
import { Empty, StageBar, StateTag } from "../../components/ui";
import type { ScreenProps } from "../../App";

/** Accueil : grande zone de dépôt + fil d'activité. */
export function Dashboard({ go }: ScreenProps) {
  const { b, jobs, feed, setHover, toast, globalPaused } = useVk();
  const [over, setOver] = useState(false);

  // Glisser-déposer natif (Tauri fournit les chemins réels des fichiers).
  useEffect(() => {
    if (!isTauri() || !b) return;
    let un: (() => void) | undefined;
    import("@tauri-apps/api/webview").then(({ getCurrentWebview }) =>
      getCurrentWebview()
        .onDragDropEvent((e) => {
          const p = e.payload;
          if (p.type === "enter" || p.type === "over") {
            setOver(true);
            setHover(true);
          } else if (p.type === "drop") {
            setOver(false);
            setHover(false);
            b.submitPaths(p.paths).then((js) => toast(`${js.length} fichier(s) ajouté(s) à la file`, "ok"));
          } else {
            setOver(false);
            setHover(false);
          }
        })
        .then((u) => (un = u)),
    );
    return () => un?.();
  }, [b, setHover, toast]);

  const recent = jobs.slice(0, 14);

  return (
    <div className="home">
      <div
        className={`dropzone ${over ? "over" : ""}`}
        onDragEnter={(e) => {
          e.preventDefault();
          setOver(true);
          setHover(true);
        }}
        onDragOver={(e) => e.preventDefault()}
        onDragLeave={() => {
          setOver(false);
          setHover(false);
        }}
        onDrop={(e) => {
          e.preventDefault();
          setOver(false);
          setHover(false);
          if (!isTauri()) {
            const names = Array.from(e.dataTransfer.files).map((f) => f.name);
            b?.submitPaths(names).then((js) => toast(`${js.length} fichier(s) ajouté(s) (démo)`, "ok"));
          }
        }}
        role="region"
        aria-label="Zone de dépôt"
      >
        <div className="drop-glyph">⇣</div>
        <div className="drop-title">Dépose tes fichiers ici</div>
        <div className="drop-sub">PDF, Word, Markdown, HTML, exports ChatGPT/Claude… — rien n'est écrit sans plan révisable.</div>
        {globalPaused && <div className="drop-paused">En pause : conversion et masquage continuent, l'IA attend.</div>}
      </div>
      <aside className="feed" aria-label="Fil d'activité">
        <h3>Activité</h3>
        {recent.length === 0 && <Empty>Aucun job pour l'instant.</Empty>}
        <ul className="jobs">
          {recent.map((j) => (
            <li key={j.id} className="job" onClick={() => j.state === "needs_review" && go("review")}>
              <div className="job-line">
                <span className="job-name" title={j.source.path ?? j.source.name}>
                  {j.source.name}
                </span>
                <StateTag job={j} />
              </div>
              <StageBar job={j} />
              {j.last_error && <div className={j.state === "failed" ? "job-err" : "muted"}>{j.last_error}</div>}
            </li>
          ))}
        </ul>
        <h3>Journal</h3>
        <ul className="log">
          {feed.slice(0, 12).map((f) => (
            <li key={f.at + f.text} className={`log-${f.level}`}>
              {new Date(f.at).toLocaleTimeString()} · {f.text}
            </li>
          ))}
        </ul>
      </aside>
    </div>
  );
}
