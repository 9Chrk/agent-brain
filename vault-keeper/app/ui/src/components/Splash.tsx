import { useEffect, useRef, useState } from "react";
import { Logo } from "../brand/Logo";
import { useVk } from "../store";
import { bootSteps, SLOW_MS, SPLASH_GUARD_MS, stamp } from "./splashSequence";
import "./splash.css";

const EXIT_MS = 260;

const reducedMotion = () => typeof matchMedia !== "undefined" && matchMedia("(prefers-reduced-motion: reduce)").matches;

/**
 * Écran de démarrage Synapse : emblème vectoriel lumineux dont l'aura suit l'avancement
 * RÉEL du démarrage, accompagné du journal mono horodaté. Aucune attente artificielle :
 * sortie immédiate dès que le moteur et les coffres sont prêts.
 */
export function Splash() {
  const { b, status, ready } = useVk();
  const [reduced] = useState(reducedMotion);
  const [out, setOut] = useState(false);
  const [gone, setGone] = useState(false);
  const [slow, setSlow] = useState(false);
  const t0 = useRef(performance.now());
  const marks = useRef(new Map<string, number>());

  const steps = bootSteps({
    core: !!b,
    vaults: status ? status.vaults.length : null,
    ready,
    pendingJobs: status?.pending_jobs ?? 0,
    providers: status ? status.providers.filter((p) => p.enabled).length : 0,
  });
  for (const s of steps) if (s.done && !marks.current.has(s.key)) marks.current.set(s.key, performance.now() - t0.current);
  const doneCount = steps.filter((s) => s.done).length;
  const allDone = doneCount === steps.length;
  const cur = steps.findIndex((s) => !s.done);
  const ratio = steps.length > 0 ? doneCount / steps.length : 1;

  useEffect(() => {
    const guard = setTimeout(() => setOut(true), SPLASH_GUARD_MS); // ne jamais bloquer l'app
    const lag = setTimeout(() => setSlow(true), SLOW_MS);
    return () => {
      clearTimeout(guard);
      clearTimeout(lag);
    };
  }, []);

  useEffect(() => {
    if (!allDone) return;
    const id = setTimeout(() => setOut(true), reduced ? 0 : 120);
    return () => clearTimeout(id);
  }, [allDone, reduced]);

  useEffect(() => {
    if (!out) return;
    const id = setTimeout(() => setGone(true), reduced ? 0 : EXIT_MS);
    return () => clearTimeout(id);
  }, [out, reduced]);

  if (gone) return null;
  const readyAt = allDone ? Math.max(...steps.map((s) => marks.current.get(s.key) ?? 0)) : null;
  return (
    <div
      className={`splash${out ? " out" : ""}${reduced ? " still" : ""}`}
      role="progressbar"
      aria-label="Démarrage de Synapse"
      aria-valuemin={0}
      aria-valuemax={steps.length}
      aria-valuenow={doneCount}
      aria-valuetext={allDone ? "Prêt" : steps[cur]?.label}
    >
      <div className="splash-stage">
        <div className="splash-mark" style={{ ["--boot" as string]: ratio }} aria-hidden="true">
          <div className="splash-aura" />
          <Logo size={76} />
        </div>
        <div className="splash-name">Synapse</div>
        <ol className="splash-log" aria-hidden="true">
          {steps.map((s, i) =>
            s.done || i === cur ? (
              <li key={s.key} className={s.done ? "done" : "cur"}>
                <span className="ts">{s.done ? stamp(marks.current.get(s.key) ?? 0) : "·······"}</span>
                <span className="st">{s.done ? "◆" : "◇"}</span>
                <span className="lb">{s.label}</span>
                <span className="in">{s.done ? s.info : slow ? "lent…" : <span className="caret" />}</span>
              </li>
            ) : null,
          )}
          {readyAt !== null && (
            <li className="ok">
              <span className="ts">{stamp(readyAt)}</span>
              <span className="st">◈</span>
              <span className="lb">prêt</span>
              <span className="in" />
            </li>
          )}
        </ol>
      </div>
    </div>
  );
}
