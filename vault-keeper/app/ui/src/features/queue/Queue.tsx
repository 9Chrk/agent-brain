import { useState } from "react";
import { STATE_LABEL, fmtTokens, type JobState } from "../../ipc/api";
import { useVk } from "../../store";
import { isPurged, purgeMessage } from "./purge";
import { Empty, Panel, StageBar, StateTag } from "../../components/ui";
import { Icon } from "../../components/Icon";
import type { ScreenProps } from "../../nav";

/** États « en cours » : ce qui demande encore du travail. À revoir → À réviser ; terminé → Historique. */
export const ACTIVE: JobState[] = ["queued", "running", "paused", "waiting_budget", "failed"];

/** En cours : jobs actifs, estimation tokens, réessayer / annuler / prioriser. Une fonction, un seul écran. */
export function Queue({ go }: ScreenProps) {
  const { b, jobs, status, toast, refresh } = useVk();
  const [f, setF] = useState<JobState | "all">("all");
  const [confirmId, setConfirmId] = useState<string | null>(null);
  const active = jobs.filter((j) => ACTIVE.includes(j.state));
  const list = active.filter((j) => f === "all" || j.state === f);
  const toReview = jobs.filter((j) => j.state === "needs_review").length;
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
              const n = x === "all" ? active.length : (status?.counts[x] ?? 0);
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
      <table className="table">
        <thead>
          <tr>
            <th>Fichier</th>
            <th>État</th>
            <th>Étape</th>
            <th>≈ tokens</th>
            <th>Prio</th>
            <th />
          </tr>
        </thead>
        <tbody>
          {list.map((j) => (
            <tr key={j.id}>
              <td title={j.source.path ?? ""}>
                {j.source.name}
                {j.last_error && <div className="job-err">{j.last_error}</div>}
              </td>
              <td>
                <StateTag job={j} />
              </td>
              <td>
                <StageBar job={j} />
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
                  <>
                    <button className="btn btn-sm" onClick={() => act(b!.setPriority(j.id, j.priority + 10), "Priorité augmentée")} title="Passer devant" aria-label="Prioriser">
                      <Icon name="send" size={13} />
                    </button>
                    <button className="btn btn-sm" onClick={() => act(b!.cancel(j.id), "Annulé")}>
                      Annuler
                    </button>
                  </>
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
    </Panel>
  );
}
