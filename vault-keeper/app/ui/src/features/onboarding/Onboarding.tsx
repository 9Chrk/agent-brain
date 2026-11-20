import { useEffect, useMemo, useState } from "react";
import type { Answer, Question } from "../../ipc/api";
import { useVk } from "../../store";
import { Panel, Pre } from "../../components/ui";
import { nextQuestion } from "./flow";

/** Onboarding par QCM : le questionnaire est une donnée (presets/questionnaire.yaml). */
export function Onboarding() {
  const { b, toast, refresh } = useVk();
  const [qs, setQs] = useState<Question[]>([]);
  const [answers, setAnswers] = useState<Record<string, Answer>>({});
  const [history, setHistory] = useState<string[]>([]);
  const [cur, setCur] = useState<Question | null>(null);
  const [draft, setDraft] = useState<Answer>("");
  const [done, setDone] = useState<string | null | undefined>(undefined);

  useEffect(() => {
    b?.questionnaire().then((q) => {
      setQs(q);
      setCur(nextQuestion(q, null, {}));
    });
  }, [b]);

  useEffect(() => {
    if (!cur) return;
    const prev = answers[cur.id];
    setDraft(prev ?? (cur.kind === "single" || cur.kind === "multi" ? (cur.default ? [cur.default] : []) : (cur.default ?? "")));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [cur]);

  const progress = useMemo(() => (qs.length ? Math.round((history.length / qs.length) * 100) : 0), [history, qs]);

  const next = async () => {
    if (!cur) return;
    const empty = Array.isArray(draft) ? draft.length === 0 : !draft.trim();
    const a = { ...answers };
    if (empty) delete a[cur.id];
    else a[cur.id] = draft;
    setAnswers(a);
    setHistory([...history, cur.id]);
    const n = nextQuestion(qs, cur.id, a);
    if (n) setCur(n);
    else {
      try {
        const custom = await b!.finishOnboarding(a);
        setDone(custom);
        toast("Configuration enregistrée", "ok");
        refresh();
      } catch (e) {
        toast(String(e), "error");
      }
    }
  };
  const back = () => {
    const h = [...history];
    const prev = h.pop();
    setHistory(h);
    setCur(qs.find((q) => q.id === prev) ?? null);
  };

  if (done !== undefined)
    return (
      <Panel title="C'est prêt">
        <p>Le profil est enregistré. Dépose un fichier sur l'accueil pour commencer.</p>
        <p className="hint">Si tu as choisi une API, ajoute ta clé dans l'écran LLM (elle va dans le trousseau de l'OS).</p>
        {done && (
          <>
            <p>
              Ton besoin spécifique est décrit dans <code>CUSTOM_NEEDS.md</code>, avec un prompt prêt à coller dans ton agent :
            </p>
            <Pre text={done} />
          </>
        )}
      </Panel>
    );
  if (!cur) return <Panel title="Configuration">Chargement…</Panel>;

  const multi = cur.kind === "multi";
  const sel = Array.isArray(draft) ? draft : [];
  return (
    <Panel title="Configuration (≈ 3 min)">
      <div className="progress" aria-label={`progression ${progress} %`}>
        <span style={{ width: `${progress}%` }} />
      </div>
      <form
        className="qcm"
        onSubmit={(e) => {
          e.preventDefault();
          next();
        }}
      >
        <h3>{cur.question}</h3>
        {cur.help && <p className="hint">{cur.help}</p>}
        {(cur.kind === "single" || multi) && (
          <div className="options" role={multi ? "group" : "radiogroup"}>
            {cur.options.map((o) => (
              <label key={o.id} className={`option ${sel.includes(o.id) ? "on" : ""}`}>
                <input
                  type={multi ? "checkbox" : "radio"}
                  name={cur.id}
                  checked={sel.includes(o.id)}
                  onChange={() => setDraft(multi ? (sel.includes(o.id) ? sel.filter((x) => x !== o.id) : [...sel, o.id]) : [o.id])}
                />
                {o.label}
              </label>
            ))}
          </div>
        )}
        {(cur.kind === "text" || cur.kind === "path" || cur.kind === "number") &&
          (cur.id === "custom_needs" ? (
            <textarea rows={5} value={draft as string} onChange={(e) => setDraft(e.target.value)} placeholder="Décris librement ton besoin…" />
          ) : (
            <input autoFocus inputMode={cur.kind === "number" ? "decimal" : undefined} value={draft as string} onChange={(e) => setDraft(e.target.value)} />
          ))}
        <div className="row">
          {history.length > 0 && (
            <button type="button" className="btn" onClick={back}>
              ← Retour
            </button>
          )}
          <button className="btn btn-primary">{nextQuestion(qs, cur.id, answers) ? "Continuer →" : "Terminer"}</button>
        </div>
      </form>
    </Panel>
  );
}
