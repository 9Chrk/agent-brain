import { useEffect, useRef, useState } from "react";
import { diamondFrame } from "../brand/diamond";
import { useVk } from "../store";

const COLS = 46, ROWS = 17;

/**
 * Écran de chargement (B5) : le diamant se forme en ASCII pendant que le démarrage RÉEL avance
 * (cœur joint → profil lu → file chargée → fournisseurs). Disparaît dès que tout est prêt
 * (durée minimale courte pour que l'animation se lise ; quasi nulle en mouvement réduit).
 */
export function Splash() {
  const { b, status, ready } = useVk();
  const pre = useRef<HTMLPreElement>(null);
  const [gone, setGone] = useState(false);
  const [out, setOut] = useState(false);
  const [minDone, setMinDone] = useState(false);
  const reduced = typeof matchMedia !== "undefined" && matchMedia("(prefers-reduced-motion: reduce)").matches;

  const steps = [
    { label: "connexion au cœur", done: !!b },
    { label: "lecture du profil", done: !!status, info: status ? `${status.vaults.length} coffre(s)` : "" },
    { label: "file d'attente", done: ready, info: ready ? `${status?.pending_jobs ?? 0} en attente` : "" },
    { label: "fournisseurs", done: ready && !!status, info: status ? `${status.providers.filter((p) => p.enabled).length} actif(s)` : "" },
  ];
  const doneCount = steps.filter((s) => s.done).length;
  const all = doneCount === steps.length;

  useEffect(() => {
    const id = setTimeout(() => setMinDone(true), reduced ? 150 : 1500);
    // garde-fou : ne jamais bloquer l'app derrière le splash
    const guard = setTimeout(() => setOut(true), 8000);
    return () => {
      clearTimeout(id);
      clearTimeout(guard);
    };
  }, [reduced]);

  useEffect(() => {
    if (all && minDone) setOut(true);
  }, [all, minDone]);

  useEffect(() => {
    if (!out) return;
    const id = setTimeout(() => setGone(true), reduced ? 0 : 450);
    return () => clearTimeout(id);
  }, [out, reduced]);

  // animation hors React : on écrit directement le texte (pas de re-rendu par image)
  const target = useRef(0);
  target.current = doneCount / steps.length;
  useEffect(() => {
    if (gone) return;
    let raf = 0, p = 0;
    const t0 = performance.now();
    const tick = (now: number) => {
      const t = (now - t0) / 1000;
      // la forme progresse avec le temps, plafonnée par le démarrage réel
      p = reduced ? 1 : Math.min(Math.max(target.current, 0.35) , p + 0.018, 1);
      if (pre.current) pre.current.textContent = diamondFrame(COLS, ROWS, p, t).join("\n");
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [gone, reduced]);

  if (gone) return null;
  return (
    <div className={`splash ${out ? "out" : ""}`} role="progressbar" aria-label="Démarrage de Vault Keeper" aria-valuemin={0} aria-valuemax={steps.length} aria-valuenow={doneCount}>
      <div className="splash-inner">
        <pre ref={pre} className="splash-art" aria-hidden="true" />
        <div className="splash-name">Vault Keeper</div>
        <div className="meter splash-bar">
          <span style={{ transform: `scaleX(${doneCount / steps.length})` }} />
        </div>
        <ul className="splash-steps">
          {steps.map((s, i) => (
            <li key={s.label} className={s.done ? "done" : i === doneCount ? "cur" : ""}>
              <span>
                <span className="st">{s.done ? "◆" : i === doneCount ? "◇" : "·"}</span> {s.label}
              </span>
              <span>{s.info}</span>
            </li>
          ))}
        </ul>
      </div>
    </div>
  );
}
