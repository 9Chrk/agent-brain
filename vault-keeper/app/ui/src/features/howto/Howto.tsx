import { useEffect, useState } from "react";
import type { ScreenProps } from "../../nav";
import { Panel } from "../../components/ui";
import { HOWTO_STEPS, HOWTO_UI } from "./steps";
import "./howto.css";

const STEP_MS = 4500;
const reduced = () => typeof matchMedia === "function" && matchMedia("(prefers-reduced-motion: reduce)").matches;
let rememberedStep: number | null = null;

/** Comment ça marche : un fichier avance d'étape en étape (contenu : steps.ts). */
export function Howto({ go, howtoStep }: ScreenProps) {
  const n = HOWTO_STEPS.length;
  const calm = reduced();
  const initial = howtoStep ?? rememberedStep;
  const clampedInitial = initial !== null && initial >= 0 && initial < n ? initial : 0;
  const [i, setI] = useState(clampedInitial);
  const [playing, setPlaying] = useState(!calm && initial === null);
  const step = HOWTO_STEPS[i];

  useEffect(() => {
    if (howtoStep !== undefined && howtoStep !== null && howtoStep >= 0 && howtoStep < n) {
      setI(howtoStep);
      setPlaying(false);
    }
  }, [howtoStep, n]);

  useEffect(() => {
    rememberedStep = i;
  }, [i]);

  useEffect(() => {
    if (!playing || calm) return;
    const t = setTimeout(() => setI((x) => (x + 1) % n), STEP_MS);
    return () => clearTimeout(t);
  }, [playing, calm, i, n]);

  const pick = (k: number) => {
    setPlaying(false);
    setI(Math.max(0, Math.min(n - 1, k)));
  };

  const inspectScreen = (page: string) => {
    setPlaying(false);
    rememberedStep = i;
    go(page, { fromHowto: { stepIndex: i, stepTitle: step.title, total: n } });
  };

  return (
    <div className="stack stagger howto">
      <Panel title={HOWTO_UI.eyebrow} help="pipeline" tour="howto-track">
        <p className="hint howto-intro">{HOWTO_UI.intro}</p>
        <div className="howto-track" style={{ ["--n" as string]: n, ["--i" as string]: i }}>
          <div className="howto-file-row" aria-hidden="true">
            <span className="howto-file" title={HOWTO_UI.file}>
              <span className="howto-doc">▤</span>
            </span>
          </div>
          <ol className="howto-nodes">
            {HOWTO_STEPS.map((s, k) => (
              <li key={s.id}>
                <button
                  type="button"
                  className={`howto-node ${k === i ? "cur" : k < i ? "done" : ""}`}
                  aria-current={k === i ? "step" : undefined}
                  aria-label={`${k + 1}. ${s.title}`}
                  title={s.title}
                  onClick={() => pick(k)}
                >
                  <span className="howto-glyph" aria-hidden="true">
                    {s.glyph}
                  </span>
                  <span className="howto-num">{k + 1}</span>
                </button>
              </li>
            ))}
          </ol>
          <div className="ticks howto-ticks" aria-hidden="true">
            {HOWTO_STEPS.map((s, k) => (
              <i key={s.id} className={k === i ? "acc" : k < i ? "on" : ""} />
            ))}
          </div>
        </div>
        <div className="row howto-controls">
          <button className="btn btn-sm" onClick={() => pick(i - 1)} disabled={i === 0} aria-label={HOWTO_UI.prev}>
            ← {HOWTO_UI.prev}
          </button>
          <button className="btn btn-sm" onClick={() => setPlaying((p) => !p)} disabled={calm} aria-pressed={playing}>
            {playing ? `❚❚ ${HOWTO_UI.pause}` : `▶ ${HOWTO_UI.play}`}
          </button>
          <button className="btn btn-sm" onClick={() => pick(i + 1)} disabled={i === n - 1} aria-label={HOWTO_UI.next}>
            {HOWTO_UI.next} →
          </button>
          <span className="spacer" />
          <span className="hint" aria-live="polite">
            {calm ? HOWTO_UI.reduced : HOWTO_UI.stepOf(i + 1, n)}
          </span>
        </div>
      </Panel>

      <Panel title={HOWTO_UI.stepOf(i + 1, n)}>
        <div className="howto-card" key={step.id}>
          <span className="howto-big" aria-hidden="true">
            {step.glyph}
          </span>
          <div className="howto-text">
            <h3>{step.title}</h3>
            <p>{step.body}</p>
            <div className="howto-where">
              <span className="eyebrow">{HOWTO_UI.whereTitle}</span>
              <div className="row">
                {step.where.map((w) => (
                  <button key={w.page + w.label} className="btn btn-sm" onClick={() => inspectScreen(w.page)}>
                    {w.label} →
                  </button>
                ))}
              </div>
            </div>
          </div>
        </div>
      </Panel>
    </div>
  );
}

