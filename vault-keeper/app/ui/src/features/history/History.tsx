import { useCallback, useEffect, useState } from "react";
import type { HistoryDiff, HistoryEntry } from "../../ipc/api";
import { useVk } from "../../store";
import { Empty, Panel } from "../../components/ui";
import { diffLines } from "../review/diff";
import { canOpen, filesSummary, fmtDate, KIND_LABEL } from "./history";

/** Historique : ce que chaque job terminé a réellement écrit, avec diff et ouverture dans Obsidian. */
export function History() {
  const { b, jobs, toast } = useVk();
  const [items, setItems] = useState<HistoryEntry[]>([]);
  const [open, setOpen] = useState<string | null>(null);
  const [sel, setSel] = useState<{ job: string; path: string } | null>(null);
  const [diff, setDiff] = useState<HistoryDiff | null>(null);

  const load = useCallback(() => {
    if (!b) return;
    b.history(50)
      .then(setItems)
      .catch((e) => toast(String(e), "error"));
  }, [b, toast]);

  // `jobs` est rafraîchi par les événements vk-event : on recharge l'historique avec lui.
  useEffect(load, [load, jobs]);

  useEffect(() => {
    if (!b || !sel) {
      setDiff(null);
      return;
    }
    b.historyDiff(sel.job, sel.path)
      .then(setDiff)
      .catch((e) => toast(String(e), "error"));
  }, [b, sel, toast]);

  const openInObsidian = (job: string, path: string) =>
    b?.openInObsidian(job, path).catch((e) => toast(String(e), "error"));

  return (
    <Panel
      title="Historique"
      actions={
        <button className="btn btn-ghost" onClick={load}>
          Rafraîchir
        </button>
      }
    >
      {items.length === 0 ? (
        <Empty>Aucun résultat pour l'instant : les jobs terminés apparaîtront ici.</Empty>
      ) : (
        <ul className="list">
          {items.map((e) => (
            <li key={e.job_id}>
              <button className="btn btn-ghost" aria-expanded={open === e.job_id} onClick={() => setOpen(open === e.job_id ? null : e.job_id)}>
                <strong>{e.source_name}</strong> <span className={`tag tag-${e.state}`}>{e.state}</span> {fmtDate(e.updated_at)} · {e.vault_name ?? e.vault_id ?? "—"} · {filesSummary(e)}
              </button>
              {open === e.job_id && (
                <div>
                  {e.last_error && <p className="empty">{e.last_error}</p>}
                  <ul className="list">
                    {e.files.map((f) => (
                      <li key={f.path} className="row">
                        <button className="btn btn-ghost" onClick={() => setSel({ job: e.job_id, path: f.path })}>
                          <span className="tag">{KIND_LABEL[f.kind]}</span> {f.path}
                          {f.reverted && <span className="tag"> annulé</span>}
                        </button>
                        <button className="btn" disabled={!canOpen(f)} onClick={() => openInObsidian(e.job_id, f.path)}>
                          Ouvrir dans Obsidian
                        </button>
                      </li>
                    ))}
                  </ul>
                  {sel && sel.job === e.job_id && diff && (
                    <div className="diff" role="table" aria-label="Différences">
                      {diff.changed_since && <p className="empty">Le fichier a été modifié depuis l'écriture.</p>}
                      {diffLines(diff.before ?? "", diff.after ?? "").map((l, k) => (
                        <div key={k} className={`dl dl-${l.kind}`}>
                          <span className="dl-sign">{l.kind === "add" ? "+" : l.kind === "del" ? "−" : " "}</span>
                          {l.text}
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              )}
            </li>
          ))}
        </ul>
      )}
    </Panel>
  );
}
