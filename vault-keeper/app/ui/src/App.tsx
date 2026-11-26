import { useEffect, useRef, useState } from "react";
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
import { isSidebarToggle, readPref, toggleIn, usePref, visiblePages } from "./components/collapse";

export type { ScreenId, ScreenProps } from "./nav";

export function App() {
  const { status, scene, b, globalPaused, jobs } = useVk();
  const [screen, setScreen] = useState<ScreenId>(() => {
    const s = readPref("vk.screen", "home");
    return PAGES.some((p) => p.id === s) ? s : "home";
  });
  const [palette, setPalette] = useState(false);
  const [ascii, setAscii] = useState<boolean>(() => readPref("vk.ascii", true));
  // barre latérale réduite en icônes (⌘B / ⌘\) et sections repliées : mémorisées
  const [collapsed, setCollapsed] = usePref<boolean>("vk.side.collapsed", false);
  const [folded, setFolded] = usePref<string[]>("vk.nav.folded", []);
  const [opening, setOpening] = useState<string | null>(null);
  const [sideAnim, setSideAnim] = useState(false);
  const animTimer = useRef<number | undefined>(undefined);
  const toggleSide = () => {
    setCollapsed((c) => !c);
    setSideAnim(true);
    window.clearTimeout(animTimer.current);
    animTimer.current = window.setTimeout(() => setSideAnim(false), 260);
  };
  const toggleSection = (id: string) => {
    setOpening(folded.includes(id) ? id : null);
    setFolded((f) => toggleIn(f, id));
  };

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
      if (isSidebarToggle(e)) {
        e.preventDefault();
        toggleSide();
      } else if (mod && e.key.toLowerCase() === "k") {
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
      <div className={`shell${collapsed ? " side-collapsed" : ""}${sideAnim ? " side-anim" : ""}`}>
        <header className="topbar">
          <div className="brand">
            <Logo size={22} />
            <span className="brand-word">VAULT KEEPER</span>
          </div>
          <button
            className="btn btn-ghost side-toggle"
            onClick={toggleSide}
            aria-pressed={collapsed}
            aria-label={collapsed ? "Déplier la barre latérale" : "Réduire la barre latérale"}
            title={`${collapsed ? "Déplier" : "Réduire"} la barre latérale (⌘B)`}
          >
            <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.3" aria-hidden="true">
              <rect x="1.5" y="2.5" width="13" height="11" rx="2" />
              <path d="M6 2.5v11M4 6.5 2.9 8 4 9.5" />
            </svg>
          </button>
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
          <div className="top-dock" role="toolbar" aria-label="Outils">
            <div className="top-stats" aria-live="polite">
              <span title="Jobs en attente et estimation">{status ? `${status.pending_jobs} en attente ≈ ${fmtTokens(status.pending_tokens)} tok` : "…"}</span>
            </div>
            <span className="dock-sep" aria-hidden="true" />
            <button className="btn btn-ghost search-btn" onClick={() => setPalette(true)} title="Palette de commandes">
              Rechercher <span className="kbd">⌘K</span>
            </button>
            <button className={`btn ${globalPaused ? "btn-warn" : ""}`} onClick={() => b?.setPause({ scope: "global" }, !globalPaused)} title="⌘/Ctrl+Shift+P">
              {globalPaused ? "▶ Reprendre" : "❚❚ Pause"}
            </button>
          </div>
        </header>

        <nav className="sidebar" aria-label="Écrans">
          {SECTIONS.map((s) => {
            const isFolded = folded.includes(s.id);
            const pages = visiblePages(s.pages, isFolded, screen, collapsed);
            const listId = `nav-${s.id}`;
            return (
              <div key={s.id} className="nav-section" role="group" aria-label={s.label || "Accueil"}>
                {s.label && (
                  <button className="nav-head" aria-expanded={!isFolded} aria-controls={listId} onClick={() => toggleSection(s.id)} title={isFolded ? "Déplier la section" : "Replier la section"}>
                    {s.label}
                    <span className="chev" aria-hidden="true">
                      ▾
                    </span>
                  </button>
                )}
                <div id={listId} className={`nav-pages${opening === s.id ? " opening" : ""}`} onAnimationEnd={() => setOpening(null)}>
                  {pages.map((p) => (
                    <button
                      key={p.id}
                      className={`nav ${screen === p.id ? "active" : ""}`}
                      onClick={() => go(p.id)}
                      aria-current={screen === p.id ? "page" : undefined}
                      title={collapsed ? `${p.label}${p.key ? ` · ⌘${p.key}` : ""}` : p.key ? `⌘${p.key}` : undefined}
                    >
                      <span className="glyph" aria-hidden="true">
                        {p.glyph}
                      </span>
                      <span className="label">{p.label}</span>
                      {!!counts[p.id] && <span className="badge">{counts[p.id]}</span>}
                    </button>
                  ))}
                </div>
              </div>
            );
          })}
          <div className="sidebar-foot" aria-hidden={collapsed}>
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
