import { useEffect, useState } from "react";
import { STATE_LABEL, fmtTokens, type Job, type JobState } from "../../ipc/api";
import { useVk } from "../../store";
import { isPurged, purgeMessage } from "./purge";
import { Empty, Panel, StageBar, StateTag } from "../../components/ui";
import { Icon } from "../../components/Icon";
import type { ScreenProps } from "../../nav";

/** États « en cours » : ce qui demande encore du travail. À revoir → À réviser ; terminé → Historique. */
export const ACTIVE: JobState[] = ["queued", "running", "paused", "waiting_budget", "failed"];

const PAGE = 50;
const STAGE_LABEL: Record<Job["stage"], string> = {
  detect: "Détection",
  convert: "Conversion",
  archive: "Archivage",
  redact: "Masquage",
  classify: "Classement",
  route: "Aiguillage",
  distill: "Synthèse",
  plan: "Plan",
  review: "Revue",
  apply: "Écriture",
  garden: "Jardinage",
};

/** En cours : jobs actifs, estimation tokens, réessayer / annuler / prioriser. Une fonction, un seul écran. */
export function Queue({ go }: ScreenProps) {
  const { b, jobs, status, toast, refresh } = useVk();
  const [f, setF] = useState<JobState | "all">("all");
  const [limit, setLimit] = useState(PAGE);
  const [confirmId, setConfirmId] = useState<string | null>(null);
  const active = jobs.filter((j) => ACTIVE.includes(j.state));
  const list = active.filter((j) => f === "all" || j.state === f);
  const shown = list.slice(0, limit);
  const totalActive = status ? ACTIVE.reduce((acc, s) => acc + (status.counts[s] ?? 0), 0) : active.length;
  const toReview = status ? (status.counts.needs_review ?? 0) : jobs.filter((j) => j.state === "needs_review").length;

  useEffect(() => {
    setLimit(PAGE);
  }, [f]);

  useEffect(() => {
    if (!confirmId) return;
    const onEsc = (e: KeyboardEvent) => {
      if (e.key === "Escape") setConfirmId(null);
    };
    window.addEventListener("keydown", onEsc);
    return () => window.removeEventListener("keydown", onEsc);
  }, [confirmId]);

  const act = async (p: Promise<unknown>, msg: string) => {
    try {
      await p;
      toast(msg, "ok");
      refresh();
    } catch (e) {
      toast(String(e), "error");
    }
  };
  const doPurge = async (id: string) => {
    setConfirmId(null);
    try {
      toast(purgeMessage(await b!.purge(id)), "ok");
      refresh();
    } catch (e) {
      toast(String(e), "error");
    }
  };
  const failedCount = status?.counts.failed ?? 0;
  const doRetryFailed = async () => {
    try {
      const n = await b!.retryFailed();
      toast(`${n} job(s) relancé(s)`, "ok");
      refresh();
    } catch (e) {
      toast(String(e), "error");
    }
  };
  return (
    <Panel
      plain
      title="Jobs en cours"
      actions={
        <>
          <div className="chips" role="tablist" aria-label="Filtrer par état">
            {(["all", ...ACTIVE] as const).map((x) => {
              const n = x === "all" ? totalActive : (status?.counts[x] ?? 0);
              return (
                <button key={x} role="tab" aria-selected={f === x} className={`chip ${f === x ? "on" : ""}`} onClick={() => setF(x)}>
                  {x === "all" ? "Tous" : STATE_LABEL[x]}
                  {n > 0 && <span className="chip-n">{n}</span>}
                </button>
              );
            })}
          </div>
          <div className="row">
            {failedCount > 0 && (
              <button className="btn btn-sm" onClick={doRetryFailed}>
                Relancer les échecs ({failedCount})
              </button>
            )}
            <span className="muted">≈ {fmtTokens(status?.pending_tokens ?? 0)} tokens en attente</span>
            {toReview > 0 && (
              <button className="btn btn-sm btn-ghost" onClick={() => go("review")}>
                {toReview} à réviser
                <Icon name="chevron" size={12} className="ico-next" />
              </button>
            )}
            <button className="btn btn-sm btn-ghost" onClick={() => go("history")}>
              Terminés
              <Icon name="chevron" size={12} className="ico-next" />
            </button>
          </div>
        </>
      }
    >
      {list.length === 0 && <Empty>{f === "all" ? "Rien en cours. Les fichiers déposés ou détectés apparaissent ici le temps de leur traitement." : "Aucun job dans cet état."}</Empty>}
      {list.length > 0 && (
        <>
          <div style={{ overflowX: "auto" }}>
            <table className="table">
              <thead>
                <tr>
                  <th>Fichier</th>
                  <th>État</th>
                  <th>Étape</th>
                  <th>≈ tokens</th>
                  <th>Prio</th>
                  <th>Actions</th>
                </tr>
              </thead>
              <tbody>
                {shown.map((j) => (
                  <tr key={j.id}>
                    <td title={j.source.path ?? ""}>
                      {j.source.name}
                      {j.last_error && <div className="job-err">{j.last_error}</div>}
                    </td>
                    <td>
                      <StateTag job={j} />
                    </td>
                    <td>
                      <div className="row" style={{ gap: 8 }}>
                        <StageBar job={j} />
                        <span className="muted" style={{ fontSize: 11.5 }}>{STAGE_LABEL[j.stage]}</span>
                      </div>
                    </td>
                    <td>{fmtTokens(j.est_tokens)}</td>
                    <td>{j.priority}</td>
                    <td className="row">
                      {["failed", "cancelled", "waiting_budget", "paused"].includes(j.state) && (
                        <button className="btn btn-sm" onClick={() => act(b!.retry(j.id), "Relancé")}>
                          Réessayer
                        </button>
                      )}
                      {["queued", "paused", "waiting_budget"].includes(j.state) && (
                        <button className="btn btn-sm" onClick={() => act(b!.setPriority(j.id, j.priority + 10), "Priorité augmentée")} title="Passer devant" aria-label="Prioriser">
                          <Icon name="send" size={13} />
                        </button>
                      )}
                      {["queued", "running", "paused", "waiting_budget"].includes(j.state) && (
                        <button className="btn btn-sm" onClick={() => act(b!.cancel(j.id), "Annulé")}>
                          Annuler
                        </button>
                      )}
                      {j.state === "failed" && !isPurged(j) &&
                        (confirmId === j.id ? (
                          <span className="row" role="alertdialog" aria-label="Confirmer la purge">
                            <span className="muted">Purger ce job ? Ses écritures dans le coffre seront annulées et son archive brute supprimée.</span>
                            <button className="btn btn-sm btn-danger" onClick={() => doPurge(j.id)}>
                              Confirmer
                            </button>
                            <button className="btn btn-sm" onClick={() => setConfirmId(null)}>
                              Annuler
                            </button>
                          </span>
                        ) : (
                          <button className="btn btn-sm btn-danger" onClick={() => setConfirmId(j.id)}>
                            Purger
                          </button>
                        ))}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          {list.length > limit && (
            <div className="row" style={{ marginTop: 12, justifyContent: "space-between" }}>
              <span className="muted">
                {shown.length} affichés sur {list.length} récents
                {totalActive > active.length && f === "all" ? ` (${totalActive} actifs au total)` : ""}
              </span>
              <button className="btn btn-sm" onClick={() => setLimit((n) => n + PAGE)}>
                Afficher {Math.min(PAGE, list.length - limit)} de plus
              </button>
            </div>
          )}
        </>
      )}
    </Panel>
  );
}
