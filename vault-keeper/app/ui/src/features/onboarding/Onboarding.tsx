import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { Answer, Question } from "../../ipc/api";
import type { ScreenProps } from "../../nav";
import { useVk } from "../../store";
import { Pre } from "../../components/ui";
import { Logo } from "../../brand/Logo";
import { diamondFrame } from "../../brand/diamond";
import { nextQuestion } from "./flow";
import { estimateTotal, initialDraft, isEmpty, optionGlyph, progressRatio, splitQuestion, summaryLines, toggleOption } from "./view";
import "./onboarding.css";

const reducedMotion = () => typeof window !== "undefined" && !!window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;

/** Diamant ASCII qui se forme avec la progression (statique si mouvement réduit). */
function Diamond({ progress, cols = 30, rows = 15 }: { progress: number; cols?: number; rows?: number }) {
  const [frame, setFrame] = useState(() => diamondFrame(cols, rows, progress, 0).join("\n"));
  const target = useRef(progress);
  target.current = progress;
  const still = reducedMotion();
  useEffect(() => {
    if (still) {
      setFrame(diamondFrame(cols, rows, progress, 0).join("\n"));
      return;
    }
    let raf = 0;
    let last = 0;
    let shown = 0;
    const t0 = performance.now();
    const tick = (now: number) => {
      raf = requestAnimationFrame(tick);
      if (now - last < 80) return; // ~12 i/s suffit pour de l'ASCII
      last = now;
      shown += (target.current - shown) * 0.18;
      if (Math.abs(target.current - shown) < 0.002) shown = target.current;
      setFrame(diamondFrame(cols, rows, shown, (now - t0) / 1000).join("\n"));
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [cols, rows, still, still ? progress : 0]);
  return (
    <pre className="onb-diamond" aria-hidden="true">
      {frame}
    </pre>
  );
}

function Profile({ lines, progress, pending }: { lines: { id: string; key: string; value: string }[]; progress: number; pending?: string }) {
  return (
    <aside className="onb-profile panel" aria-label="Aperçu du profil">
      <div className="eyebrow">Aperçu du profil</div>
      <Diamond progress={progress} />
      <div className="onb-readout" aria-live="polite">
        {lines.length === 0 ? (
          <div className="onb-row muted">
            <span>—</span>
            <b>en attente de réponses</b>
          </div>
        ) : (
          lines.map((l) => (
            <div key={l.id} className={`onb-row ${l.id === pending ? "pending" : ""}`}>
              <span>{l.key}</span>
              <b>{l.value}</b>
            </div>
          ))
        )}
      </div>
      <div className="onb-pct">
        <span>profil</span>
        <b>{Math.round(progress * 100).toString().padStart(3, " ")} %</b>
      </div>
    </aside>
  );
}

/** Onboarding par QCM : le questionnaire est une donnée (presets/questionnaire.yaml). Une question par écran. */
export function Onboarding({ go }: Partial<ScreenProps> = {}) {
  const { b, toast, refresh } = useVk();
  const [qs, setQs] = useState<Question[]>([]);
  const [answers, setAnswers] = useState<Record<string, Answer>>({});
  const [history, setHistory] = useState<string[]>([]);
  const [cur, setCur] = useState<Question | null>(null);
  const [draft, setDraft] = useState<Answer>("");
  const [done, setDone] = useState<string | null | undefined>(undefined);
  const [dir, setDir] = useState<"fwd" | "back">("fwd");
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    b?.questionnaire().then((q) => {
      setQs(q);
      setCur(nextQuestion(q, null, {}));
    });
  }, [b]);

  useEffect(() => {
    if (cur) setDraft(initialDraft(cur, answers[cur.id]));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [cur]);

  // Réponses « en direct » (le brouillon courant compte pour l'aperçu et l'estimation).
  const live = useMemo(() => {
    if (!cur) return answers;
    const a = { ...answers };
    if (isEmpty(draft)) delete a[cur.id];
    else a[cur.id] = draft;
    return a;
  }, [answers, cur, draft]);

  const total = useMemo(() => estimateTotal(qs, history.length, cur, live), [qs, history, cur, live]);
  const progress = done !== undefined ? 1 : progressRatio(history.length, total);
  const lines = useMemo(() => summaryLines(qs, live, cur ? [...history, cur.id] : history), [qs, live, history, cur]);
  const isLast = cur ? !nextQuestion(qs, cur.id, live) : false;

  const next = useCallback(async () => {
    if (!cur || busy) return;
    const a = live;
    setAnswers(a);
    setHistory((h) => [...h, cur.id]);
    setDir("fwd");
    const n = nextQuestion(qs, cur.id, a);
    if (n) {
      setCur(n);
      return;
    }
    setBusy(true);
    try {
      const custom = await b!.finishOnboarding(a);
      setDone(custom);
      toast("Configuration enregistrée", "ok");
      refresh();
    } catch (e) {
      setHistory((h) => h.slice(0, -1));
      toast(String(e), "error");
    } finally {
      setBusy(false);
    }
  }, [cur, busy, live, qs, b, toast, refresh]);

  const back = useCallback(() => {
    if (!history.length) return;
    const h = [...history];
    const prev = h.pop();
    if (cur) setAnswers(live); // garde le brouillon courant si on revient plus tard
    setHistory(h);
    setDir("back");
    setCur(qs.find((q) => q.id === prev) ?? null);
  }, [history, cur, live, qs]);

  // Clavier : 1-9 = options, Entrée = suivant, Retour arrière / Alt+← = précédent (hors champ de saisie).
  useEffect(() => {
    if (!cur || done !== undefined) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey) return;
      const el = e.target as HTMLElement | null;
      const typing =
        !!el && ((el.tagName === "INPUT" && !["radio", "checkbox"].includes((el as HTMLInputElement).type)) || el.tagName === "TEXTAREA" || el.isContentEditable);
      if (e.altKey && e.key === "ArrowLeft") {
        e.preventDefault();
        back();
        return;
      }
      if (typing) return;
      if ((cur.kind === "single" || cur.kind === "multi") && /^[1-9]$/.test(e.key)) {
        const o = cur.options[Number(e.key) - 1];
        if (o) {
          e.preventDefault();
          setDraft((d) => toggleOption(cur, d, o.id));
        }
      } else if (e.key === "Enter" && !(el && el.tagName === "BUTTON")) {
        e.preventDefault();
        next();
      } else if (e.key === "Backspace") {
        e.preventDefault();
        back();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [cur, done, next, back]);

  if (done !== undefined)
    return (
      <div className="onb">
        <section className="onb-stage onb-final stagger">
          <div className="eyebrow">Configuration terminée</div>
          <div className="onb-final-mark">
            <Diamond progress={1} cols={44} rows={21} />
          </div>
          <h1 className="onb-q">C'est prêt.</h1>
          <p className="onb-help">Le profil est enregistré. Dépose un fichier sur l'accueil pour commencer.</p>
          <div className="onb-readout onb-final-readout">
            {summaryLines(qs, answers, history).map((l) => (
              <div key={l.id} className="onb-row">
                <span>{l.key}</span>
                <b>{l.value}</b>
              </div>
            ))}
          </div>
          <p className="hint">Si tu as choisi une API, ajoute ta clé dans l'écran LLM (elle va dans le trousseau de l'OS).</p>
          {done && (
            <div className="onb-custom">
              <p>
                Ton besoin spécifique est décrit dans <code>CUSTOM_NEEDS.md</code>, avec un prompt prêt à coller dans ton agent :
              </p>
              <Pre text={done} />
            </div>
          )}
          <div className="onb-actions">
            <button type="button" className="btn btn-primary btn-lg" autoFocus onClick={() => go?.("home")}>
              Ouvrir l'accueil →
            </button>
          </div>
        </section>
      </div>
    );

  if (!cur)
    return (
      <div className="onb">
        <section className="onb-stage empty-state">
          <Logo size={40} mono />
          <b>Chargement du questionnaire…</b>
        </section>
      </div>
    );

  const multi = cur.kind === "multi";
  const choice = cur.kind === "single" || multi;
  const sel = Array.isArray(draft) ? draft : [];
  const step = history.length + 1;
  const text = splitQuestion(cur);

  return (
    <div className="onb">
      <section className="onb-stage">
        <header className="onb-head">
          <Logo size={22} />
          <div className="eyebrow">
            Question {step} / ~{total}
          </div>
        </header>
        <div className="ticks onb-ticks" aria-hidden="true">
          {Array.from({ length: total }, (_, i) => (
            <i key={i} className={i < history.length ? "on" : i === history.length ? "acc" : ""} />
          ))}
        </div>
        <form
          key={cur.id}
          className={`onb-q-wrap onb-${dir}`}
          onSubmit={(e) => {
            e.preventDefault();
            next();
          }}
        >
          <hgroup className="onb-title">
            <h1 className="onb-q" id={`q-${cur.id}`}>
              {text.title}
            </h1>
            {text.notes.length > 0 && (
              <p className="onb-sub" id={`qs-${cur.id}`}>
                {text.notes.map((n, i) => (
                  <span key={n}>
                    {i > 0 && <span className="onb-sub-sep" aria-hidden="true"> · </span>}
                    {n}
                  </span>
                ))}
              </p>
            )}
          </hgroup>
          {choice && (
            <div className={`onb-options ${cur.options.length <= 3 ? "few" : ""}`} role={multi ? "group" : "radiogroup"} aria-labelledby={`q-${cur.id}`}>
              {cur.options.map((o, i) => {
                const on = sel.includes(o.id);
                return (
                  <label key={o.id} className={`onb-opt ${on ? "on" : ""}`} style={{ animationDelay: `calc(var(--stagger) * ${Math.min(i, 6)})` }}>
                    <input type={multi ? "checkbox" : "radio"} name={cur.id} checked={on} onChange={() => setDraft(toggleOption(cur, draft, o.id))} />
                    <span className="onb-glyph" aria-hidden="true">
                      {optionGlyph(o.id, o.label)}
                    </span>
                    <span className="onb-label">{o.label}</span>
                    <span className="onb-key kbd" aria-hidden="true">
                      {i < 9 ? i + 1 : ""}
                    </span>
                    <span className="onb-check" aria-hidden="true">
                      {on ? "✓" : multi ? "□" : "○"}
                    </span>
                  </label>
                );
              })}
            </div>
          )}
          {!choice &&
            (cur.id === "custom_needs" ? (
              <textarea className="onb-input" rows={5} autoFocus aria-labelledby={`q-${cur.id}`} aria-describedby={text.notes.length ? `qs-${cur.id}` : undefined} value={draft as string} onChange={(e) => setDraft(e.target.value)} placeholder="Décris librement ton besoin… (facultatif)" />
            ) : (
              <div className="onb-field">
                <span className="onb-prompt" aria-hidden="true">
                  {cur.kind === "path" ? "⌂ " : cur.kind === "number" ? "# " : "› "}
                </span>
                <input
                  className="onb-input"
                  autoFocus
                  aria-labelledby={`q-${cur.id}`}
                  aria-describedby={text.notes.length ? `qs-${cur.id}` : undefined}
                  inputMode={cur.kind === "number" ? "decimal" : undefined}
                  spellCheck={cur.kind === "text"}
                  value={draft as string}
                  onChange={(e) => setDraft(e.target.value)}
                  placeholder={cur.kind === "path" ? "~/Obsidian/MonCoffre" : cur.kind === "number" ? "0" : "Ta réponse…"}
                />
              </div>
            ))}
          {cur.kind === "path" && <p className="hint">Chemin absolu ou commençant par « ~ ». Tu pourras le changer plus tard dans Coffres.</p>}
          <div className="onb-actions">
            {history.length > 0 && (
              <button type="button" className="btn btn-ghost btn-lg" onClick={back}>
                ← Retour
              </button>
            )}
            <button className="btn btn-primary btn-lg" disabled={busy}>
              {busy ? "Enregistrement…" : isLast ? "Terminer" : isEmpty(draft) ? "Passer →" : "Continuer →"}
            </button>
          </div>
          <p className="onb-keys hint">
            {choice && (
              <>
                <span className="kbd">1</span>–<span className="kbd">9</span> choisir ·{" "}
              </>
            )}
            <span className="kbd">Entrée</span> suivant
            {history.length > 0 && (
              <>
                {" "}
                · <span className="kbd">⌫</span> / <span className="kbd">Alt ←</span> retour
              </>
            )}
          </p>
        </form>
      </section>
      <Profile lines={lines} progress={progress} pending={cur.id} />
    </div>
  );
}
