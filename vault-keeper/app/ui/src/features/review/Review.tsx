import { useCallback, useEffect, useMemo, useState } from "react";
import type { ScreenProps } from "../../nav";
import type { Job, OpPreview, ProfileJson, WritePlan } from "../../ipc/api";
import { useVk } from "../../store";
import { Empty, LoadingBlock, Panel, Pre } from "../../components/ui";
import { MarkdownView } from "../../components/MarkdownView";
import { undoFeedback } from "../history/model";
import { diffLines } from "./diff";

type WriteOp = WritePlan["ops"][number];

interface OpEdit {
  title?: string;
  folder?: string;
  tags?: string;
  body?: string;
}

type ViewTab = "diff" | "preview" | "edit";

type ReviewLoad =
  | { key: string; preview: OpPreview[]; plan: WritePlan; prompt: string | null; revision: string }
  | { key: string; error: string };

function errorText(err: unknown): string {
  if (err && typeof err === "object" && "message" in err && typeof (err as { message: unknown }).message === "string") {
    return (err as { message: string }).message;
  }
  return String(err);
}

function isRevisionConflict(err: unknown): boolean {
  if (err && typeof err === "object" && "code" in err) {
    const code = String((err as { code: unknown }).code).toLowerCase();
    if (code === "conflict" || code === "revision_conflict") return true;
  }
  return /conflit|conflict|révision|revision|a changé|rouvrir|obsolète|stale/i.test(errorText(err));
}

function sanitizeSlug(title: string): string {
  return title.replace(/[\\/:*?"<>|#^[\]]/g, " ").replace(/\s+/g, " ").trim() || "note";
}

function fmValue(fm: [string, string][], key: string): string {
  return fm.find(([k]) => k === key)?.[1] ?? "";
}

/** Revue des WritePlan : aperçu Markdown, diff, édition complète, triage clavier et lot confiance haute. */
export function Review({ go, focusJobId, clearFocusJob }: ScreenProps) {
  const { b, jobs, lastSyncedAt, toast, refresh } = useVk();
  const [profile, setProfile] = useState<ProfileJson | null>(null);
  const [fetchedPending, setFetchedPending] = useState<Job[] | null>(null);
  const [listReload, setListReload] = useState(0);
  const [sel, setSel] = useState<string | null>(focusJobId ?? null);
  const [loaded, setLoaded] = useState<ReviewLoad | null>(null);
  const [loadAttempt, setLoadAttempt] = useState(0);
  const [conflictError, setConflictError] = useState<{ jobId: string; message: string } | null>(null);
  const [showPrompt, setShowPrompt] = useState(false);
  const [tab, setTab] = useState<ViewTab>("diff");
  const [edits, setEdits] = useState<Record<number, OpEdit>>({});
  const [batchBusy, setBatchBusy] = useState(false);

  const hasByStates = typeof b?.listJobsByStates === "function";

  useEffect(() => {
    if (!b || !hasByStates) return;
    let cancelled = false;
    b.listJobsByStates(["needs_review"], 200, 0)
      .then((list) => {
        if (!cancelled) setFetchedPending(list);
      })
      .catch((err) => {
        if (!cancelled) toast(errorText(err), "error");
      });
    return () => {
      cancelled = true;
    };
  }, [b, hasByStates, lastSyncedAt, listReload, toast]);

  useEffect(() => {
    if (!b || !hasByStates || typeof b.onEvent !== "function") return;
    let un: (() => void) | undefined;
    let cancelled = false;
    b.onEvent((e) => {
      if (e.type === "job_updated") {
        setListReload((n) => n + 1);
      }
    })
      .then((detach) => {
        if (cancelled) detach();
        else un = detach;
      })
      .catch(() => {});
    return () => {
      cancelled = true;
      un?.();
    };
  }, [b, hasByStates]);

  const pending = useMemo(
    () => (hasByStates && fetchedPending !== null ? fetchedPending : jobs.filter((j) => j.state === "needs_review")),
    [hasByStates, fetchedPending, jobs],
  );

  useEffect(() => {
    if (!b) return;
    b.profileJson().then(setProfile).catch(() => {});
  }, [b]);

  useEffect(() => {
    if (focusJobId && pending.some((j) => j.id === focusJobId)) {
      setSel(focusJobId);
      clearFocusJob?.();
    }
  }, [focusJobId, pending, clearFocusJob]);

  const current = (sel && pending.some((j) => j.id === sel) ? sel : null) ?? pending[0]?.id ?? null;
  const currentJob = pending.find((j) => j.id === current) ?? null;
  const reviewKey = JSON.stringify([current, currentJob?.updated_at, currentJob?.last_error, loadAttempt]);
  const selectedLoad = loaded?.key === reviewKey ? loaded : null;
  const loadError = selectedLoad && "error" in selectedLoad ? selectedLoad.error : null;
  const preview = selectedLoad && "preview" in selectedLoad ? selectedLoad : null;
  const pv = preview?.preview ?? [];
  const prompt = preview?.prompt ?? null;
  const plan = preview?.plan ?? null;

  const allowedFolders = useMemo(() => {
    if (!plan || !profile) return [];
    const v = profile.vaults.find((x) => x.id === plan.vault);
    if (!v) return [];
    const set = new Set<string>([v.inbox_dir, ...Object.keys(v.folders ?? {})]);
    return Array.from(set).filter(Boolean).sort();
  }, [plan, profile]);

  useEffect(() => {
    if (!b || !current) return;
    let cancelled = false;
    setLoaded(null);
    setConflictError(null);
    setShowPrompt(false);
    setEdits({});
    setTab("diff");
    b.reviewSnapshot(current)
      .then(([preview, plan, prompt, revision]) => {
        if (cancelled) return;
        setLoaded(plan?.job_id === current
          ? { key: reviewKey, preview, plan, prompt, revision }
          : { key: reviewKey, error: "Plan introuvable pour ce job." });
      })
      .catch((error) => {
        if (!cancelled) setLoaded({ key: reviewKey, error: errorText(error) });
      });
    return () => { cancelled = true; };
  }, [b, current, reviewKey]);

  const editedPlan = useCallback((): WritePlan | undefined => {
    if (!plan || Object.keys(edits).length === 0) return undefined;
    const ops: WriteOp[] = plan.ops.map((o, idx) => {
      const ed = edits[idx];
      if (!ed) return o;
      if (o.op === "create_note") {
        const curDir = o.path.includes("/") ? o.path.split("/").slice(0, -1).join("/") : "";
        const curFile = o.path.split("/").pop() ?? "note.md";
        const dir = (ed.folder ?? curDir).replace(/\/+$/, "");
        const title = ed.title !== undefined ? ed.title.trim() : fmValue(o.frontmatter, "title");
        const nextFile = ed.title !== undefined ? `${sanitizeSlug(title)}.md` : curFile;
        const path = dir ? `${dir}/${nextFile}` : nextFile;
        let fm = o.frontmatter.map(([k, v]) => {
          if (k === "title" && ed.title !== undefined) return [k, title] as [string, string];
          if (k === "tags" && ed.tags !== undefined) {
            const list = ed.tags
              .split(",")
              .map((t) => t.trim().replace(/^#/, ""))
              .filter(Boolean);
            return [k, `[${list.join(", ")}]`] as [string, string];
          }
          return [k, v] as [string, string];
        });
        if (ed.tags !== undefined && !fm.some(([k]) => k === "tags")) {
          const list = ed.tags
            .split(",")
            .map((t) => t.trim().replace(/^#/, ""))
            .filter(Boolean);
          if (list.length) fm = [...fm, ["tags", `[${list.join(", ")}]`]];
        }
        return { ...o, path, frontmatter: fm, body: ed.body !== undefined ? ed.body : o.body };
      }
      if (o.op === "append_section" && ed.body !== undefined) {
        return { ...o, body: ed.body };
      }
      if (o.op === "append_bullet" && ed.body !== undefined) {
        return { ...o, bullet: ed.body };
      }
      return o;
    });
    return { ...plan, ops };
  }, [plan, edits]);

  const act = useCallback(
    async (f: () => Promise<unknown>, msg: string, undoJobId?: string) => {
      try {
        await f();
        setConflictError(null);
        toast(
          msg,
          "ok",
          undoJobId && b
            ? {
                label: "Annuler",
                run: () => {
                  b.undoJob(undoJobId)
                    .then((report) => {
                      const fb = undoFeedback(report);
                      toast(fb.text, fb.level === "ok" ? "info" : fb.level);
                      setListReload((n) => n + 1);
                      void refresh();
                    })
                    .catch((err) => toast(errorText(err), "error"));
                },
              }
            : undefined,
        );
        setSel(null);
        setListReload((n) => n + 1);
        void refresh();
      } catch (e) {
        const message = errorText(e);
        if (isRevisionConflict(e) && current) {
          setConflictError({ jobId: current, message });
          toast(message, "warn", {
            label: "Recharger",
            run: () => setLoadAttempt((n) => n + 1),
          });
        } else {
          toast(message, "error");
        }
      }
    },
    [b, current, refresh, toast],
  );

  const approveHighConfidence = async () => {
    if (!b || batchBusy) return;
    setBatchBusy(true);
    let applied = 0;
    let belowThreshold = 0;
    let conflicts = 0;
    let errors = 0;
    const batch = pending.slice();
    try {
      for (const j of batch) {
        let snapshot: Awaited<ReturnType<typeof b.reviewSnapshot>>;
        try {
          snapshot = await b.reviewSnapshot(j.id);
        } catch {
          errors++;
          continue;
        }
        if (snapshot[1].confidence < 0.85) {
          belowThreshold++;
          continue;
        }
        try {
          await b.approve(j.id, undefined, snapshot[3]);
          applied++;
        } catch (err) {
          if (isRevisionConflict(err)) conflicts++;
          else errors++;
        }
      }

      const parts: string[] = [];
      if (applied > 0) parts.push(`${applied} plan(s) appliqué(s)`);
      if (belowThreshold > 0) parts.push(`${belowThreshold} sous le seuil (< 85 %)`);
      if (conflicts > 0) parts.push(`${conflicts} conflit(s) de révision`);
      if (errors > 0) parts.push(`${errors} erreur(s)`);

      if (applied === 0 && conflicts === 0 && errors === 0) {
        toast("Aucun plan avec confiance ≥ 85 %", "info");
      } else {
        const level = errors > 0 && applied === 0 ? "error" : conflicts > 0 || errors > 0 ? "warn" : "ok";
        toast(parts.join(" · "), level);
      }
      setSel(null);
    } finally {
      setListReload((n) => n + 1);
      void refresh();
      setBatchBusy(false);
    }
  };

  // Raccourcis clavier de triage : J/K navigation, A accepter, I inbox, R rejeter, E éditer.
  useEffect(() => {
    if (!current || !b) return;
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.tagName === "SELECT" || target.isContentEditable)) {
        return;
      }
      if (e.metaKey || e.ctrlKey || e.altKey) return;
      const key = e.key.toLowerCase();
      const idx = pending.findIndex((j) => j.id === current);
      if (key === "j" && idx >= 0 && idx < pending.length - 1) {
        e.preventDefault();
        setSel(pending[idx + 1].id);
      } else if (key === "k" && idx > 0) {
        e.preventDefault();
        setSel(pending[idx - 1].id);
      } else if (key === "a" && preview) {
        e.preventDefault();
        void act(() => b.approve(current, editedPlan(), preview.revision), "Plan appliqué", current);
      } else if (key === "i" && preview) {
        e.preventDefault();
        void act(() => b.sendToInbox(current, preview.revision), "Envoyé en Inbox", current);
      } else if (key === "r") {
        e.preventDefault();
        void act(() => b.reject(current), "Rejeté");
      } else if (key === "e" && plan) {
        e.preventDefault();
        setTab((t) => (t === "edit" ? "preview" : "edit"));
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [current, b, pending, act, editedPlan, plan, preview]);

  const setEdit = (idx: number, patch: Partial<OpEdit>) =>
    setEdits((prev) => ({ ...prev, [idx]: { ...prev[idx], ...patch } }));

  if (pending.length === 0)
    return (
      <Panel title="En attente" help="revue">
        <Empty kind="review" go={go} />
      </Panel>
    );

  const hasEdits = Object.keys(edits).length > 0;
  const activeConflict = conflictError && conflictError.jobId === current ? conflictError.message : null;

  return (
    <div className="review">
      <Panel
        title={`En attente (${pending.length})`}
        help="revue"
        actions={
          pending.length > 1 && (
            <button
              className="btn btn-sm"
              disabled={batchBusy}
              onClick={approveHighConfidence}
              title="Applique automatiquement les plans dont la confiance est ≥ 85 %"
            >
              {batchBusy ? "Application…" : "Accepter ≥ 85 %"}
            </button>
          )
        }
      >
        <ul className="list">
          {pending.map((j) => (
            <li key={j.id} className={j.id === current ? "sel" : ""} onClick={() => setSel(j.id)}>
              {j.source.name}
            </li>
          ))}
        </ul>
        <p className="hint" style={{ marginTop: 10 }}>
          Clavier : <kbd className="kbd">J</kbd>/<kbd className="kbd">K</kbd> naviguer · <kbd className="kbd">A</kbd> accepter · <kbd className="kbd">E</kbd> éditer · <kbd className="kbd">I</kbd> inbox · <kbd className="kbd">R</kbd> rejeter
        </p>
      </Panel>
      <Panel
        title="Plan d'écriture"
        help="plan"
        actions={
          current && (
            <>
              <div className="chips" role="tablist" aria-label="Mode d'affichage du plan">
                {(
                  [
                    ["preview", "Aperçu"],
                    ["diff", "Diff"],
                    ["edit", hasEdits ? "Éditer •" : "Éditer"],
                  ] as const
                ).map(([id, label]) => (
                  <button
                    key={id}
                    role="tab"
                    aria-selected={tab === id}
                    disabled={!plan}
                    className={`chip ${tab === id ? "on" : ""}`}
                    onClick={() => setTab(id)}
                  >
                    {label}
                  </button>
                ))}
              </div>
              <button className="btn btn-primary" disabled={!preview} onClick={() => preview && act(() => b!.approve(current, editedPlan(), preview.revision), "Plan appliqué", current)}>
                {hasEdits ? "Accepter (modifié)" : "Accepter"}
              </button>
              <button className="btn" disabled={!preview} onClick={() => preview && act(() => b!.sendToInbox(current, preview.revision), "Envoyé en Inbox", current)}>
                Envoyer en Inbox
              </button>
              <button className="btn btn-danger" onClick={() => act(() => b!.reject(current), "Rejeté")}>
                Rejeter
              </button>
            </>
          )
        }
      >
        {current && !selectedLoad && <LoadingBlock label="Chargement du plan…" rows={2} />}
        {loadError && (
          <div className="callout warn" role="alert">
            <p>{loadError}</p>
            <button type="button" className="btn btn-sm" onClick={() => setLoadAttempt((attempt) => attempt + 1)}>Réessayer</button>
          </div>
        )}
        {activeConflict && (
          <div className="callout warn" role="alert">
            <p>Conflit de révision : {activeConflict}</p>
            <button type="button" className="btn btn-sm" onClick={() => setLoadAttempt((attempt) => attempt + 1)}>
              Recharger le plan
            </button>
          </div>
        )}
        {currentJob?.last_error && (
          <p className="callout warn" role="alert">
            {currentJob.last_error}
          </p>
        )}
        {plan && (
          <p className="meta">
            Confiance <b>{Math.round(plan.confidence * 100)} %</b> — {plan.rationale}
          </p>
        )}
        {pv.map((p, i) => {
          const opLabel: Record<string, string> = {
            create_note: "Créer la note",
            append_bullet: "Ajouter une entrée",
            append_section: "Ajouter une section",
            add_link: "Ajouter un lien",
            move_to_inbox: "Envoyer en Inbox",
          };
          const op = plan?.ops[i];
          const ed = edits[i] ?? {};
          const previewContent =
            op?.op === "create_note" && (ed.body !== undefined || ed.title !== undefined || ed.tags !== undefined)
              ? `---\ntitle: ${ed.title ?? fmValue(op.frontmatter, "title")}\ntags: [${(ed.tags ?? fmValue(op.frontmatter, "tags").replace(/^\[|\]$/g, ""))}]\n---\n${ed.body ?? op.body}`
              : p.after;

          return (
            <div key={i} className="op">
              <div className="op-head">
                <span className="tag">{opLabel[p.op] ?? p.op}</span>{" "}
                <span>
                  {op?.op === "create_note" && (ed.folder !== undefined || ed.title !== undefined)
                    ? `${(ed.folder ?? (op.path.includes("/") ? op.path.split("/").slice(0, -1).join("/") : "")).replace(/\/+$/, "")}/${ed.title !== undefined ? `${sanitizeSlug(ed.title)}.md` : op.path.split("/").pop()}`
                    : p.path}
                </span>
              </div>

              {tab === "preview" && (
                <div style={{ padding: "12px 14px", border: "1px solid var(--border)", borderRadius: "var(--r)", background: "var(--bg-1)" }}>
                  <MarkdownView content={previewContent} />
                </div>
              )}

              {tab === "diff" && <ReviewDiffBlock path={p.path} before={p.before ?? ""} after={previewContent} />}

              {tab === "edit" && op && (
                <div className="op-editor" style={{ display: "flex", flexDirection: "column", gap: 8, padding: 12, border: "1px solid var(--border)", borderRadius: "var(--r)", background: "var(--bg-1)" }}>
                  {op.op === "create_note" && (
                    <>
                      <div className="row" style={{ gap: 8, flexWrap: "wrap" }}>
                        <label style={{ flex: "2 1 200px", display: "flex", flexDirection: "column", gap: 4, fontSize: 12 }}>
                          <span className="muted">Titre</span>
                          <input
                            value={ed.title ?? fmValue(op.frontmatter, "title")}
                            onChange={(e) => setEdit(i, { title: e.target.value })}
                          />
                        </label>
                        {allowedFolders.length > 0 && (
                          <label style={{ flex: "1 1 160px", display: "flex", flexDirection: "column", gap: 4, fontSize: 12 }}>
                            <span className="muted">Dossier cible</span>
                            <select
                              value={ed.folder ?? (op.path.includes("/") ? op.path.split("/").slice(0, -1).join("/") : "")}
                              onChange={(e) => setEdit(i, { folder: e.target.value })}
                            >
                              {allowedFolders.map((f) => (
                                <option key={f} value={f}>
                                  {f}
                                </option>
                              ))}
                            </select>
                          </label>
                        )}
                      </div>
                      <label style={{ display: "flex", flexDirection: "column", gap: 4, fontSize: 12 }}>
                        <span className="muted">Tags (séparés par des virgules)</span>
                        <input
                          value={ed.tags ?? fmValue(op.frontmatter, "tags").replace(/^\[|\]$/g, "")}
                          onChange={(e) => setEdit(i, { tags: e.target.value })}
                          placeholder="ex: cours, algo, synthèse"
                        />
                      </label>
                      <label style={{ display: "flex", flexDirection: "column", gap: 4, fontSize: 12 }}>
                        <span className="muted">Contenu Markdown</span>
                        <textarea
                          rows={12}
                          style={{ fontFamily: "var(--mono)", fontSize: 12.5, lineHeight: 1.5 }}
                          value={ed.body ?? op.body}
                          onChange={(e) => setEdit(i, { body: e.target.value })}
                        />
                      </label>
                    </>
                  )}
                  {op.op === "append_section" && (
                    <label style={{ display: "flex", flexDirection: "column", gap: 4, fontSize: 12 }}>
                      <span className="muted">Contenu de la section « {op.heading} »</span>
                      <textarea
                        rows={8}
                        style={{ fontFamily: "var(--mono)", fontSize: 12.5, lineHeight: 1.5 }}
                        value={ed.body ?? op.body}
                        onChange={(e) => setEdit(i, { body: e.target.value })}
                      />
                    </label>
                  )}
                  {op.op === "append_bullet" && (
                    <label style={{ display: "flex", flexDirection: "column", gap: 4, fontSize: 12 }}>
                      <span className="muted">Puce à ajouter sous « {op.section} »</span>
                      <input
                        value={ed.body ?? op.bullet}
                        onChange={(e) => setEdit(i, { body: e.target.value })}
                      />
                    </label>
                  )}
                  {op.op !== "create_note" && op.op !== "append_section" && op.op !== "append_bullet" && (
                    <p className="hint">Cette opération ({opLabel[p.op] ?? p.op}) s'applique directement sans édition libre.</p>
                  )}
                </div>
              )}
            </div>
          );
        })}
        {prompt && (
          <div className="prompt-box">
            <button className="btn btn-sm" onClick={() => setShowPrompt((s) => !s)}>
              {showPrompt ? "Masquer" : "Voir"} le prompt envoyé au modèle
            </button>
            {showPrompt && <Pre text={prompt} />}
          </div>
        )}
      </Panel>
    </div>
  );
}

function ReviewDiffBlock({ path, before, after }: { path: string; before: string; after: string }) {
  const rows = useMemo(() => diffLines(before, after), [before, after]);
  return (
    <div className="diff" role="region" aria-label={`Différences pour ${path}`}>
      {rows.map((l, k) => (
        <div key={k} className={`dl dl-${l.kind}`}>
          <span className="dl-sign">{l.kind === "add" ? "+" : l.kind === "del" ? "−" : " "}</span>
          {l.text}
        </div>
      ))}
    </div>
  );
}
