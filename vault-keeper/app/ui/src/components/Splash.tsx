import { useEffect, useRef, useState } from "react";
import { carveFrame } from "../brand/carve";
import { useVk } from "../store";
import { advanceCarve, bootSteps, SLOW_MS, SPLASH_GUARD_MS, stamp } from "./splashSequence";
import "./splash.css";

const COLS = 46, ROWS = 17;
const EXIT_MS = 260;

const reducedMotion = () => typeof matchMedia !== "undefined" && matchMedia("(prefers-reduced-motion: reduce)").matches;

/**
 * Écran de démarrage : le diamant est TAILLÉ en ASCII (gangue brute → plans de coupe →
 * facettes → trou de serrure) au rythme du démarrage RÉEL, dont les étapes s'inscrivent dans
 * un journal mono horodaté. Aucune barre factice, aucune attente artificielle : la taille ne
 * devance jamais le démarrage et se termine en ≤ 0,45 s une fois tout prêt. Sortie : le diamant
 * plonge vers l'avant pendant que le fond devient un verre dépoli qui s'éclaircit sur l'app.
 * Mouvement réduit : image statique, disparition immédiate.
 */
export function Splash() {
  const { b, status, ready } = useVk();
  const rockRef = useRef<HTMLPreElement>(null);
  const gemRef = useRef<HTMLPreElement>(null);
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

  // l'état de démarrage lu par la boucle d'animation (hors React : aucun re-rendu par image)
  const boot = useRef({ ratio: 0, all: false });
  boot.current = { ratio: doneCount / steps.length, all: allDone };

  useEffect(() => {
    const guard = setTimeout(() => setOut(true), SPLASH_GUARD_MS); // ne jamais bloquer l'app
    const lag = setTimeout(() => setSlow(true), SLOW_MS);
    return () => {
      clearTimeout(guard);
      clearTimeout(lag);
    };
  }, []);

  // mouvement réduit : image finale d'emblée, sortie dès que tout est prêt
  useEffect(() => {
    if (!reduced) return;
    const f = carveFrame(COLS, ROWS, 1, 0);
    if (gemRef.current) gemRef.current.textContent = f.gem.join("\n");
    if (allDone) setOut(true);
  }, [reduced, allDone]);

  useEffect(() => {
    if (reduced || gone) return;
    let raf = 0, p = 0, last = performance.now(), ended = false;
    const tick = (now: number) => {
      p = advanceCarve(p, (now - last) / 1000, boot.current.ratio, boot.current.all);
      last = now;
      const f = carveFrame(COLS, ROWS, p, (now - t0.current) / 1000);
      if (rockRef.current) rockRef.current.textContent = f.rock.join("\n");
      if (gemRef.current) gemRef.current.textContent = f.gem.join("\n");
      if (p >= 1 && boot.current.all && !ended) {
        ended = true;
        setOut(true);
      }
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [reduced, gone]);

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
      aria-label="Démarrage de Vault Keeper"
      aria-valuemin={0}
      aria-valuemax={steps.length}
      aria-valuenow={doneCount}
      aria-valuetext={allDone ? "Prêt" : steps[cur]?.label}
    >
      <div className="splash-stage">
        <div className="splash-gem" aria-hidden="true">
          <pre ref={rockRef} className="splash-rock" />
          <pre ref={gemRef} className="splash-art" />
        </div>
        <div className="splash-name">Vault Keeper</div>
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
