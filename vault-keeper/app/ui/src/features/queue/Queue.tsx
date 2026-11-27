import { useState } from "react";
import { STATE_LABEL, fmtTokens, type JobState } from "../../ipc/api";
import { useVk } from "../../store";
import { isPurged, purgeMessage } from "./purge";
import { Empty, Panel, StageBar, StateTag } from "../../components/ui";

const FILTERS: (JobState | "all")[] = ["all", "queued", "running", "paused", "waiting_budget", "needs_review", "failed", "applied", "skipped", "cancelled"];

/** File : jobs par état, estimation tokens, réessayer / annuler / prioriser / défaire. */
export function Queue() {
  const { b, jobs, status, toast, refresh } = useVk();
  const [f, setF] = useState<JobState | "all">("all");
  const [confirmId, setConfirmId] = useState<string | null>(null);
  const list = jobs.filter((j) => f === "all" || j.state === f);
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
      title="File"
      actions={
        <span className="row">
          {failedCount > 0 && (
            <button className="btn btn-sm" onClick={doRetryFailed}>
              Relancer les échecs ({failedCount})
            </button>
          )}
          <span className="muted">
            {status?.pending_jobs ?? 0} job(s) en attente ≈ {fmtTokens(status?.pending_tokens ?? 0)} tokens
          </span>
        </span>
      }
    >
      <div className="chips" role="tablist">
        {FILTERS.map((x) => (
          <button key={x} role="tab" aria-selected={f === x} className={`chip ${f === x ? "on" : ""}`} onClick={() => setF(x)}>
            {x === "all" ? "tous" : STATE_LABEL[x]} {x !== "all" && status?.counts[x] ? `(${status.counts[x]})` : ""}
          </button>
        ))}
      </div>
      {list.length === 0 && <Empty>Aucun job dans cet état.</Empty>}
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
                    <button className="btn btn-sm" onClick={() => act(b!.setPriority(j.id, j.priority + 10), "Priorité augmentée")} title="Prioriser">
                      ↑
                    </button>
                    <button className="btn btn-sm" onClick={() => act(b!.cancel(j.id), "Annulé")}>
                      Annuler
                    </button>
                  </>
                )}
                {!isPurged(j) &&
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
                {j.state === "applied" && (
                  <button
                    className="btn btn-sm btn-danger"
                    onClick={() =>
                      act(
                        b!.undoJob(j.id).then(([, c]) => c.length && toast(`${c.length} fichier(s) modifié(s) depuis : non annulé(s)`, "warn")),
                        "Écritures annulées",
                      )
                    }
                  >
                    Défaire
                  </button>
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </Panel>
  );
}
