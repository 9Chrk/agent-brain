import { useCallback, useEffect, useMemo, useState } from "react";
import { STATE_LABEL, type HistoryDiff, type HistoryEntry } from "../../ipc/api";
import { useVk } from "../../store";
import type { ScreenProps } from "../../nav";
import { Empty, Panel } from "../../components/ui";
import { Icon } from "../../components/Icon";
import { NoteDrawer, type NoteTarget } from "../../components/NoteDrawer";
import { isPurged, purgeMessage } from "../queue/purge";
import { diffLines } from "../review/diff";
import { canOpen, filesSummary, fmtDate, KIND_LABEL } from "./model";

const WINDOWS = [
  { h: 1, label: "1 h" },
  { h: 24, label: "24 h" },
  { h: 24 * 7, label: "7 j" },
];

/** Annuler par période (ex-Réglages) : deux clics, le second confirme. Les fichiers modifiés depuis sont signalés. */
function UndoWindow({ onDone }: { onDone: () => void }) {
  const { b, toast } = useVk();
  const [armed, setArmed] = useState<number | null>(null);
  useEffect(() => {
    if (armed === null) return;
    const id = setTimeout(() => setArmed(null), 4000);
    return () => clearTimeout(id);
  }, [armed]);
  return (
    <div className="row undo-window" role="group" aria-label="Annuler les écritures récentes">
      <span className="hint">Annuler :</span>
      {WINDOWS.map((w) => (
        <button
          key={w.h}
          className={`btn btn-sm ${armed === w.h ? "btn-warn" : ""}`}
          onClick={() => {
            if (armed !== w.h) return setArmed(w.h);
            setArmed(null);
            b!.undoHours(w.h)
              .then(([n, c]) => {
                toast(`${n} écriture(s) annulée(s)`, "ok");
                if (c.length) toast(`${c.length} fichier(s) modifié(s) depuis : à vérifier à la main`, "warn");
                onDone();
              })
              .catch((e) => toast(String(e), "error"));
          }}
        >
          {armed === w.h ? `Confirmer ${w.label} ?` : w.label}
        </button>
      ))}
    </div>
  );
}

/** Historique : ce que chaque job terminé a réellement écrit, avec diff, aperçu Markdown et ouverture dans Obsidian. */
export function History({ go, focusJobId, clearFocusJob }: ScreenProps) {
  const { b, jobs, toast, refresh } = useVk();
  const [confirmPurge, setConfirmPurge] = useState<string | null>(null);
  const [items, setItems] = useState<HistoryEntry[]>([]);
  const [stateFilter, setStateFilter] = useState<"all" | "applied" | "failed" | "skipped" | "cancelled">("all");
  const [vaultFilter, setVaultFilter] = useState<string>("");
  const [searchQ, setSearchQ] = useState("");
  const [limit, setLimit] = useState(50);
  const [open, setOpen] = useState<string | null>(focusJobId ?? null);
  const [sel, setSel] = useState<{ job: string; path: string } | null>(null);
  const [diff, setDiff] = useState<HistoryDiff | null>(null);
  const [previewNote, setPreviewNote] = useState<NoteTarget | null>(null);

  useEffect(() => {
    if (focusJobId) {
      setOpen(focusJobId);
      clearFocusJob?.();
    }
  }, [focusJobId, clearFocusJob]);

  const load = useCallback(() => {
    if (!b) return;
    b.history(limit)
      .then(setItems)
      .catch((e) => toast(String(e), "error"));
  }, [b, limit, toast]);

  const terminalSig = useMemo(
    () =>
      jobs
        .filter((j) => j.state === "applied" || j.state === "failed" || j.state === "skipped" || j.state === "cancelled")
        .map((j) => `${j.id}:${j.state}:${j.updated_at}`)
        .join("|"),
    [jobs],
  );

  useEffect(load, [load, terminalSig]);

  useEffect(() => {
    if (!confirmPurge) return;
    const onEsc = (e: KeyboardEvent) => {
      if (e.key === "Escape") setConfirmPurge(null);
    };
    window.addEventListener("keydown", onEsc);
    return () => window.removeEventListener("keydown", onEsc);
  }, [confirmPurge]);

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

  const undo = (job: string) =>
    b!
      .undoJob(job)
      .then(([, changed]) => {
        toast("Écritures annulées", "ok");
        if (changed.length) toast(`${changed.length} fichier(s) modifié(s) depuis : non annulé(s)`, "warn");
        refresh();
        load();
      })
      .catch((e) => toast(String(e), "error"));

  const purge = (job: string) => {
    setConfirmPurge(null);
    b!
      .purge(job)
      .then((r) => {
        toast(purgeMessage(r), "ok");
        refresh();
        load();
      })
      .catch((e) => toast(String(e), "error"));
  };

  const vaults = Array.from(new Set(items.map((e) => e.vault_name ?? e.vault_id).filter((v): v is string => !!v)));
  const qNorm = searchQ.trim().toLowerCase();
  const filtered = items.filter(
    (e) =>
      (stateFilter === "all" || e.state === stateFilter) &&
      (!vaultFilter || (e.vault_name ?? e.vault_id) === vaultFilter) &&
      (!qNorm ||
        e.source_name.toLowerCase().includes(qNorm) ||
        e.files.some((f) => f.path.toLowerCase().includes(qNorm))),
  );

  return (
    <>
      <Panel
        plain
        title="Écritures"
        help="annulation"
        actions={
          <>
            <input
              type="search"
              placeholder="Filtrer par fichier…"
              aria-label="Filtrer l'historique par nom de fichier"
              value={searchQ}
              onChange={(e) => setSearchQ(e.target.value)}
              style={{ height: 28, fontSize: 12, width: 165 }}
            />
            <div className="chips" role="tablist" aria-label="Filtrer l'historique par état">
              {(
                [
                  ["all", "Tous"],
                  ["applied", "Appliqués"],
                  ["failed", "Échecs"],
                  ["skipped", "Ignorés"],
                  ["cancelled", "Annulés"],
                ] as const
              ).map(([id, label]) => (
                <button
                  key={id}
                  role="tab"
                  aria-selected={stateFilter === id}
                  className={`chip ${stateFilter === id ? "on" : ""}`}
                  onClick={() => setStateFilter(id)}
                >
                  {label}
                </button>
              ))}
            </div>
            {vaults.length > 1 && (
              <select
                aria-label="Filtrer par coffre"
                value={vaultFilter}
                onChange={(e) => setVaultFilter(e.target.value)}
                style={{ height: 28, fontSize: 12 }}
              >
                <option value="">Tous les coffres</option>
                {vaults.map((v) => (
                  <option key={v} value={v}>
                    {v}
                  </option>
                ))}
              </select>
            )}
            <UndoWindow onDone={load} />
            <button className="btn btn-sm btn-ghost" onClick={load}>
              <Icon name="refresh" size={14} />
              Rafraîchir
            </button>
          </>
        }
      >
        {filtered.length === 0 ? (
          items.length === 0 ? (
            <Empty kind="history" go={go} />
          ) : (
            <Empty>Aucune entrée ne correspond à ce filtre.</Empty>
          )
        ) : (
          <>
            <ul className="hist">
              {filtered.map((e) => (
                <li key={e.job_id} className={open === e.job_id ? "open" : ""}>
                  <button className="hist-row" aria-expanded={open === e.job_id} onClick={() => setOpen(open === e.job_id ? null : e.job_id)}>
                    <Icon name="chevron" size={13} className="chev" />
                    <span className="hist-name" title={e.source_name}>
                      {e.source_name}
                    </span>
                    <span className={`tag tag-${e.state}`}>{STATE_LABEL[e.state]}</span>
                    <span className="hist-vault">{e.vault_name ?? e.vault_id ?? "—"}</span>
                    <span className="hist-files">{filesSummary(e)}</span>
                    <time className="hist-date">{fmtDate(e.updated_at)}</time>
                  </button>
                  {open === e.job_id && (
                    <div className="hist-body">
                      <div className="row hist-actions">
                        {e.state === "applied" && e.files.some((f) => !f.reverted) && (
                          <button className="btn btn-sm" onClick={() => undo(e.job_id)}>
                            Défaire ces écritures
                          </button>
                        )}
                        {!isPurged(e) &&
                          (confirmPurge === e.job_id ? (
                            <span className="row" role="alertdialog" aria-label="Confirmer la purge">
                              <span className="muted">Ses écritures seront annulées et son archive brute supprimée.</span>
                              <button className="btn btn-sm btn-danger" onClick={() => purge(e.job_id)}>
                                Confirmer
                              </button>
                              <button className="btn btn-sm" onClick={() => setConfirmPurge(null)}>
                                Annuler
                              </button>
                            </span>
                          ) : (
                            <button className="btn btn-sm btn-ghost danger-text" onClick={() => setConfirmPurge(e.job_id)}>
                              Purger
                            </button>
                          ))}
                      </div>
                      {e.last_error && <p className="empty">{e.last_error}</p>}
                      <ul className="list">
                        {e.files.map((f) => (
                          <li key={f.path} className="row">
                            <button className="btn btn-ghost" onClick={() => setSel({ job: e.job_id, path: f.path })}>
                              <span className="tag">{KIND_LABEL[f.kind]}</span> {f.path}
                              {f.reverted && <span className="tag"> annulé</span>}
                            </button>
                            {canOpen(f) && e.vault_id && f.path.endsWith(".md") && (
                              <button
                                className="btn btn-sm"
                                onClick={() => setPreviewNote({ vault: e.vault_id!, path: f.path })}
                              >
                                Aperçu
                              </button>
                            )}
                            <button className="btn" disabled={!canOpen(f)} onClick={() => openInObsidian(e.job_id, f.path)}>
                              Ouvrir dans Obsidian
                            </button>
                          </li>
                        ))}
                      </ul>
                      {sel && sel.job === e.job_id && diff && <HistoryDiffView path={sel.path} diff={diff} />}
                    </div>
                  )}
                </li>
              ))}
            </ul>
            {items.length >= limit && (
              <div className="row" style={{ marginTop: 12, justifyContent: "flex-end" }}>
                <button className="btn btn-sm" onClick={() => setLimit((n) => n + 50)}>
                  Charger 50 de plus
                </button>
              </div>
            )}
          </>
        )}
      </Panel>
      <NoteDrawer note={previewNote} onClose={() => setPreviewNote(null)} onNavigate={setPreviewNote} />
    </>
  );
}

function HistoryDiffView({ path, diff }: { path: string; diff: HistoryDiff }) {
  const rows = useMemo(() => diffLines(diff.before ?? "", diff.after ?? ""), [diff.before, diff.after]);
  return (
    <div className="diff" role="region" aria-label={`Différences pour ${path}`}>
      {diff.changed_since && <p className="empty">Le fichier a été modifié depuis l'écriture.</p>}
      {rows.map((l, k) => (
        <div key={k} className={`dl dl-${l.kind}`}>
          <span className="dl-sign">{l.kind === "add" ? "+" : l.kind === "del" ? "−" : " "}</span>
          {l.text}
        </div>
      ))}
    </div>
  );
}
