import { useEffect, useRef, useState } from "react";
import { fmtTokens, isTauri } from "../../ipc/api";
import { useVk } from "../../store";
import { StageBar, StateTag } from "../../components/ui";
import type { ScreenProps } from "../../nav";
import { Logo } from "../../brand/Logo";
import { fxRipple } from "../../ascii/bus";

const hhmm = (at: number) => new Date(at).toLocaleTimeString("fr-FR", { hour: "2-digit", minute: "2-digit" });

/** Accueil : instruments du jour, grande zone de dépôt, fil d'activité et journal. */
export function Dashboard({ go }: ScreenProps) {
  const { b, jobs, feed, setHover, toast, globalPaused, status } = useVk();
  const [over, setOver] = useState(false);
  const zone = useRef<HTMLDivElement>(null);

  /** Le fond « avale » le dépôt : anneau qui se referme sur le point de chute. */
  const dropFx = (x?: number, y?: number) => {
    const r = zone.current?.getBoundingClientRect();
    fxRipple("drop", x ?? (r ? r.left + r.width / 2 : undefined), y ?? (r ? r.top + r.height / 2 : undefined));
  };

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
            dropFx(p.position.x / devicePixelRatio, p.position.y / devicePixelRatio);
            b.submitPaths(p.paths).then((js) => toast(`${js.length} fichier(s) ajouté(s) à la file`, "ok"));
          } else {
            setOver(false);
            setHover(false);
          }
        })
        .then((u) => (un = u)),
    );
    return () => un?.();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [b, setHover, toast]);

  const today = new Date().toDateString();
  const running = jobs.filter((j) => j.state === "running" || j.state === "queued").length;
  const review = jobs.filter((j) => j.state === "needs_review").length;
  const applied = jobs.filter((j) => j.state === "applied" && new Date(j.updated_at).toDateString() === today).length;
  const failed = jobs.filter((j) => j.state === "failed").length;
  const tokens = status?.providers.reduce((a, p) => a + p.tokens_today, 0) ?? 0;
  // activité des 12 dernières heures (jobs créés / heure) en matrice de points
  const hours = Array.from({ length: 24 }, (_, i) => {
    const h0 = Date.now() - (24 - i) * 30 * 60_000;
    return jobs.filter((j) => {
      const t = new Date(j.created_at).getTime();
      return t >= h0 && t < h0 + 30 * 60_000;
    }).length;
  });
  const peak = Math.max(...hours, 1);
  const recent = jobs.slice(0, 12);

  return (
    <div className="stack">
      <section className="home-stats stagger" aria-label="Aujourd'hui" data-tour="home-stats">
        <button className="stat-tile" onClick={() => go("queue")}>
          <span className="stat">
            <span className="l">En cours</span>
            <span className="v">{running}</span>
            <span className="d">{status ? `≈ ${fmtTokens(status.pending_tokens)} tok en attente` : "…"}</span>
          </span>
        </button>
        <button className={`stat-tile ${review ? "hot" : ""}`} onClick={() => go("review")}>
          <span className="stat">
            <span className="l">À réviser</span>
            <span className="v">{review}</span>
            <span className="d">{review ? "ton accord est attendu" : "rien en attente"}</span>
          </span>
        </button>
        <button className="stat-tile" onClick={() => go("history")}>
          <span className="stat">
            <span className="l">Appliqués aujourd'hui</span>
            <span className="v">{applied}</span>
            <span className={`d ${failed ? "down" : ""}`}>{failed ? `${failed} en échec` : "aucun échec"}</span>
          </span>
        </button>
        <div className="stat-tile">
          <span className="stat">
            <span className="l">Activité · 12 h</span>
            <span className="v">{fmtTokens(tokens)}</span>
            <span className="dots" aria-label="jobs par demi-heure sur 12 heures">
              {hours.map((n, i) => (
                <i key={i} className={n ? "" : "cold"} style={{ ["--h" as string]: Math.max(0.08, n / peak) }} />
              ))}
            </span>
          </span>
        </div>
      </section>

      <div className="home">
        <div
          ref={zone}
          className={`dropzone ${over ? "over" : ""}`}
          data-tour="dropzone"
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
            dropFx(e.clientX, e.clientY);
            if (!isTauri()) {
              const names = Array.from(e.dataTransfer.files).map((f) => f.name);
              b?.submitPaths(names).then((js) => toast(`${js.length} fichier(s) ajouté(s) (démo)`, "ok"));
            }
          }}
          role="region"
          aria-label="Zone de dépôt"
        >
          <div className="drop-logo">
            <Logo size={84} />
          </div>
          <div className="drop-title">{over ? "Lâche, je m'en occupe" : "Dépose tes fichiers ici"}</div>
          <div className="drop-sub">PDF, Word, Markdown, HTML, exports ChatGPT / Claude… Rien n'est écrit dans un coffre sans plan révisable.</div>
          <div className="row drop-keys">
            <span className="kbd">⌘K</span> <span className="hint">tout rechercher</span>
            <span className="kbd">⌘⇧P</span> <span className="hint">tout mettre en pause</span>
          </div>
          {globalPaused && <div className="drop-paused">En pause : conversion et masquage continuent, l'IA attend.</div>}
        </div>

        <aside className="feed" aria-label="Fil d'activité">
          <h3>
            <span className="dot" aria-hidden="true" /> Activité
          </h3>
          {recent.length === 0 && (
            <div className="empty-state">
              <b>Rien en cours</b>
              <span>Dépose un fichier ou ajoute un dossier suivi : chaque étape s'affichera ici.</span>
              <button className="btn btn-sm" onClick={() => go("watch")}>
                Ajouter un dossier suivi
              </button>
            </div>
          )}
          <ul className="jobs">
            {recent.map((j) => (
              <li key={j.id} className={`job ${j.state === "needs_review" ? "clickable" : ""}`} onClick={() => j.state === "needs_review" && go("review")}>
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
                <time>{hhmm(f.at)}</time>
                <span>{f.text}</span>
              </li>
            ))}
            {feed.length === 0 && <li className="muted">Le journal se remplit au fil des événements.</li>}
          </ul>
        </aside>
      </div>
    </div>
  );
}
