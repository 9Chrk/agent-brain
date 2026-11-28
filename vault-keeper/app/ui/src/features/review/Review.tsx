import { useEffect, useState } from "react";
import type { ScreenProps } from "../../nav";
import type { OpPreview, WritePlan } from "../../ipc/api";
import { useVk } from "../../store";
import { Empty, Panel, Pre } from "../../components/ui";
import { diffLines } from "./diff";

/** Revue des WritePlan : diff avant/après, confiance, justification, prompt envoyé. */
export function Review({ go, focusJobId, clearFocusJob }: ScreenProps) {
  const { b, jobs, toast, refresh } = useVk();
  const pending = jobs.filter((j) => j.state === "needs_review");
  const [sel, setSel] = useState<string | null>(focusJobId ?? null);
  const [pv, setPv] = useState<OpPreview[]>([]);
  const [plan, setPlan] = useState<WritePlan | null>(null);
  const [prompt, setPrompt] = useState<string | null>(null);
  const [showPrompt, setShowPrompt] = useState(false);
  const [editTitle, setEditTitle] = useState<string | null>(null);
  useEffect(() => {
    if (focusJobId && pending.some((j) => j.id === focusJobId)) {
      setSel(focusJobId);
      clearFocusJob?.();
    }
  }, [focusJobId, pending, clearFocusJob]);
  const current = (sel && pending.some((j) => j.id === sel) ? sel : null) ?? pending[0]?.id ?? null;
  const currentJob = pending.find((j) => j.id === current) ?? null;

  useEffect(() => {
    if (!b || !current) return;
    setShowPrompt(false);
    setEditTitle(null);
    Promise.all([b.preview(current), b.planOf(current), b.promptOf(current)])
      .then(([p, pl, pr]) => {
        setPv(p);
        setPlan(pl);
        setPrompt(pr);
      })
      .catch((e) => toast(String(e), "error"));
  }, [b, current, toast]);

  const act = async (f: () => Promise<unknown>, msg: string, undoJobId?: string) => {
    try {
      await f();
      toast(
        msg,
        "ok",
        undoJobId && b
          ? {
              label: "Annuler",
              run: () => {
                b.undoJob(undoJobId)
                  .then(([n]) => {
                    toast(`${n} écriture(s) annulée(s)`, "info");
                    refresh();
                  })
                  .catch((err) => toast(String(err), "error"));
              },
            }
          : undefined,
      );
      setSel(null);
      refresh();
    } catch (e) {
      toast(String(e), "error");
    }
  };

  /** Modification simple : renommer la note créée (le chemin est recalculé côté cœur). */
  const editedPlan = (): WritePlan | undefined => {
    if (!plan || !editTitle) return undefined;
    const ops = plan.ops.map((o) => {
      if (o.op !== "create_note") return o;
      const dir = o.path.split("/").slice(0, -1).join("/");
      const safe = editTitle.replace(/[\\/:*?"<>|#^[\]]/g, " ").trim();
      return { ...o, path: `${dir}/${safe}.md`, frontmatter: o.frontmatter.map(([k, v]) => [k, k === "title" ? editTitle : v] as [string, string]) };
    });
    return { ...plan, ops };
  };

  if (pending.length === 0) return <Panel title="En attente" help="revue">
        <Empty kind="review" go={go} />
      </Panel>;

  return (
    <div className="review">
      <Panel title={`En attente (${pending.length})`} help="revue">
        <ul className="list">
          {pending.map((j) => (
            <li key={j.id} className={j.id === current ? "sel" : ""} onClick={() => setSel(j.id)}>
              {j.source.name}
            </li>
          ))}
        </ul>
      </Panel>
      <Panel
        title="Plan d'écriture"
        help="plan"
        actions={
          current && (
            <>
              <button className="btn btn-primary" onClick={() => act(() => b!.approve(current, editedPlan()), "Plan appliqué", current)}>
                Accepter
              </button>
              <button className="btn" onClick={() => act(() => b!.sendToInbox(current), "Envoyé en Inbox", current)}>
                Envoyer en Inbox
              </button>
              <button className="btn btn-danger" onClick={() => act(() => b!.reject(current), "Rejeté")}>
                Rejeter
              </button>
            </>
          )
        }
      >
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
          return (
            <div key={i} className="op">
              <div className="op-head">
                <span className="tag">{opLabel[p.op] ?? p.op}</span> <span>{p.path}</span>
                {p.op === "create_note" && (
                  <input className="inline-edit" placeholder="Renommer la note…" value={editTitle ?? ""} onChange={(e) => setEditTitle(e.target.value || null)} aria-label="Nouveau titre" />
                )}
              </div>
              <div className="diff" role="region" aria-label={`Différences pour ${p.path}`}>
                {diffLines(p.before ?? "", p.after).map((l, k) => (
                  <div key={k} className={`dl dl-${l.kind}`}>
                    <span className="dl-sign">{l.kind === "add" ? "+" : l.kind === "del" ? "−" : " "}</span>
                    {l.text}
                  </div>
                ))}
              </div>
            </div>
          );
        })}
        {prompt && (
          <div className="prompt">
            <button className="btn btn-ghost" onClick={() => setShowPrompt((s) => !s)}>
              {showPrompt ? "Masquer" : "Voir ce qui est parti"} ({prompt.length.toLocaleString()} caractères, secrets masqués)
            </button>
            {showPrompt && <Pre text={prompt} />}
          </div>
        )}
      </Panel>
    </div>
  );
}
