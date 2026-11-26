import { useEffect, useState } from "react";
import { AsciiBackground } from "./ascii/AsciiBackground";
import { fxSweep } from "./ascii/bus";
import { useVk } from "./store";
import { fmtCost, fmtTokens } from "./ipc/api";
import { PAGES, SECTIONS, findPage, type ScreenId } from "./nav";
import { Palette } from "./components/Palette";
import { Splash } from "./components/Splash";
import { Ticker, Toasts } from "./components/Live";
import { Logo } from "./brand/Logo";
import { Onboarding } from "./features/onboarding/Onboarding";

export type { ScreenId, ScreenProps } from "./nav";

function readPref<T>(k: string, d: T): T {
  try {
    const v = localStorage.getItem(k);
    return v === null ? d : (JSON.parse(v) as T);
  } catch {
    return d;
  }
}

export function App() {
  const { status, scene, b, globalPaused, jobs } = useVk();
  const [screen, setScreen] = useState<ScreenId>(() => {
    const s = readPref("vk.screen", "home");
    return PAGES.some((p) => p.id === s) ? s : "home";
  });
  const [palette, setPalette] = useState(false);
  const [ascii, setAscii] = useState<boolean>(() => readPref("vk.ascii", true));

  const go = (s: ScreenId) => {
    if (s !== screen) fxSweep();
    setScreen(s);
  };

  useEffect(() => {
    try {
      localStorage.setItem("vk.screen", JSON.stringify(screen));
      localStorage.setItem("vk.ascii", JSON.stringify(ascii));
    } catch {
      /* stockage indisponible : préférence non mémorisée */
    }
  }, [screen, ascii]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const mod = e.metaKey || e.ctrlKey;
      if (mod && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setPalette((p) => !p);
      } else if (mod && e.shiftKey && e.key.toLowerCase() === "p") {
        e.preventDefault();
        b?.setPause({ scope: "global" }, !globalPaused);
      } else if (mod && !e.shiftKey && !e.altKey) {
        const p = PAGES.find((x) => x.key === e.key);
        if (p) {
          e.preventDefault();
          go(p.id);
        }
      } else if (e.key === "Escape") setPalette(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const tokensToday = status?.providers.reduce((a, p) => a + p.tokens_today, 0) ?? 0;
  const costToday = status?.providers.reduce((a, p) => a + p.cost_today, 0) ?? 0;
  const review = jobs.filter((j) => j.state === "needs_review").length;
  const running = jobs.filter((j) => j.state === "running" || j.state === "queued").length;
  const { page, section } = findPage(screen);
  const Current = page.C;
  const firstRun = status !== null && status.vaults.length === 0;
  const counts: Record<string, number> = { review, queue: running };

  return (
    <>
      <AsciiBackground state={scene} enabled={ascii} />
      <div className="shell">
        <header className="topbar">
          <div className="brand">
            <Logo size={22} />
            <span className="brand-word">VAULT KEEPER</span>
          </div>
          <nav className="crumbs" aria-label="Fil d'Ariane">
            {section.label && (
              <>
                <span>{section.label}</span>
                <span className="sep">/</span>
              </>
            )}
            <b key={page.id} className="crumb-anim">
              {page.label}
            </b>
          </nav>
          <div className="top-stats" aria-live="polite">
            <span title="Jobs en attente et estimation">{status ? `${status.pending_jobs} en attente ≈ ${fmtTokens(status.pending_tokens)} tok` : "…"}</span>
          </div>
          <button className="btn btn-ghost search-btn" onClick={() => setPalette(true)} title="Palette de commandes">
            Rechercher <span className="kbd">⌘K</span>
          </button>
          <button className={`btn ${globalPaused ? "btn-warn" : ""}`} onClick={() => b?.setPause({ scope: "global" }, !globalPaused)} title="⌘/Ctrl+Shift+P">
            {globalPaused ? "▶ Reprendre" : "❚❚ Pause"}
          </button>
        </header>

        <nav className="sidebar" aria-label="Écrans">
          {SECTIONS.map((s, i) => (
            <div key={s.id} className="nav-section" role="group" aria-label={s.label || "Accueil"}>
              {s.label && (
                <div className="nav-head">
                  <span className="num">{String(i).padStart(2, "0")}</span>
                  {s.label}
                </div>
              )}
              {s.pages
                .filter((p) => !p.hidden)
                .map((p) => (
                  <button key={p.id} className={`nav ${screen === p.id ? "active" : ""}`} onClick={() => go(p.id)} aria-current={screen === p.id ? "page" : undefined} title={p.key ? `⌘${p.key}` : undefined}>
                    <span className="glyph" aria-hidden="true">
                      {p.glyph}
                    </span>
                    <span>{p.label}</span>
                    {!!counts[p.id] && <span className="badge">{counts[p.id]}</span>}
                  </button>
                ))}
            </div>
          ))}
          <div className="sidebar-foot">
            <div className="usage-card" title="Tokens et coût estimé aujourd'hui">
              <div className="l">
                <span>Aujourd'hui</span>
                <span>{fmtCost(costToday)}</span>
              </div>
              <div className="v">
                {fmtTokens(tokensToday)} <small>tokens</small>
              </div>
              <div className="ticks" aria-label={`${running} job(s) actif(s)`}>
                {Array.from({ length: 24 }, (_, i) => (
                  <i key={i} className={i < Math.min(running, 24) ? "acc" : ""} />
                ))}
              </div>
            </div>
          </div>
        </nav>

        <main className="content">
          {firstRun && screen !== "onboarding" ? (
            <Onboarding go={go} ascii={ascii} setAscii={setAscii} />
          ) : (
            <div className="page" key={page.id}>
              {page.id !== "home" && (
                <header className="page-head">
                  <div>
                    <div className="eyebrow">{section.label ? `${section.label} / ${page.label}` : page.label}</div>
                    <h1>{page.label}</h1>
                    <p>{page.blurb}</p>
                  </div>
                </header>
              )}
              <Current go={go} ascii={ascii} setAscii={setAscii} />
            </div>
          )}
        </main>
        <Ticker />
      </div>
      <Toasts />
      {palette && <Palette onClose={() => setPalette(false)} go={go} />}
      <Splash />
    </>
  );
}
