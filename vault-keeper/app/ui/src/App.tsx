import { Component, lazy, Suspense, useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { AsciiBackground } from "./ascii/AsciiBackground";
import { fxRipple, fxSweep } from "./ascii/bus";
import { useVk } from "./store";
import { fmtCost, fmtTokens, isTauri } from "./ipc/api";
import { PAGES, SECTIONS, findPage, tabsOf, type HowtoReturn, type ScreenId, type Section } from "./nav";
import { Palette } from "./components/Palette";
import { Splash } from "./components/Splash";
import { Grain } from "./components/Grain";
import { Ticker, Toasts } from "./components/Live";
import { Logo } from "./brand/Logo";
import { Icon } from "./components/Icon";
import { Decode } from "./components/Decode";
import { LoadingBlock } from "./components/ui";
import { installSpotlight } from "./components/spotlight";
import { applyLiquidGlass, readLiquidGlass, writeLiquidGlass } from "./design/material";
import { Dashboard } from "./features/dashboard/Dashboard";
import { Search } from "./features/search/Search";
const Onboarding = lazy(() => import("./features/onboarding/Onboarding").then((m) => ({ default: m.Onboarding })));
import { Tour } from "./features/tour/Tour";
import { TOUR_STEPS } from "./features/tour/steps";
import * as tourEngine from "./features/tour/tourEngine";
import { NotificationsProvider, useNotifications } from "./features/notifications/NotificationsProvider";
import { NotificationCenter } from "./features/notifications/NotificationCenter";
import { Bell } from "./features/notifications/Bell";
import { isSidebarToggle, readPref, toggleIn, usePref, visiblePages } from "./components/collapse";
import { RecoveryView } from "./components/RecoveryView";
import { dropReportFeedback } from "./features/drop/Drop";

export type { ScreenId, ScreenProps } from "./nav";

export function App() {
  return (
    <NotificationsProvider>
      <Shell />
    </NotificationsProvider>
  );
}

class ScreenBoundary extends Component<{ children: ReactNode }, { failed: boolean }> {
  state = { failed: false };

  static getDerivedStateFromError() {
    return { failed: true };
  }

  render() {
    if (!this.state.failed) return this.props.children;
    return (
      <div className="page" role="alert">
        <p>Impossible de charger cet écran.</p>
        <button type="button" className="btn" onClick={() => window.location.reload()}>Recharger l’application</button>
      </div>
    );
  }
}

function Shell() {
  const notif = useNotifications();
  const { status, scene, b, globalPaused, jobs, tourRequest, toast, setHover, startupError, retryStartup, ready, recovery } = useVk();
  const [screen, setScreen] = useState<ScreenId>(() => {
    const s = readPref("vk.screen", "home");
    return PAGES.some((p) => p.id === s) ? s : "home";
  });
  const [mountedHome, setMountedHome] = useState(() => screen === "home");
  const [mountedSearch, setMountedSearch] = useState(() => screen === "search");
  const [visitKeys, setVisitKeys] = useState({ home: 0, search: 0 });
  const contentRef = useRef<HTMLElement>(null);
  const [focusJobId, setFocusJobId] = useState<string | null>(null);
  const [howtoReturn, setHowtoReturn] = useState<HowtoReturn | null>(null);
  const [howtoStep, setHowtoStep] = useState<number | null>(null);
  const [globalDrag, setGlobalDrag] = useState(false);
  const [palette, setPalette] = useState(false);
  const [ascii, setAscii] = useState<boolean>(() => readPref("vk.ascii", true));
  const [liquidGlass, setLiquidGlassState] = useState<boolean>(() => readLiquidGlass());
  const setLiquidGlass = useCallback((v: boolean) => {
    setLiquidGlassState(v);
    writeLiquidGlass(v);
    applyLiquidGlass(v);
  }, []);
  useEffect(() => {
    applyLiquidGlass(liquidGlass);
  }, [liquidGlass]);
  const [tour, setTour] = useState<tourEngine.TourState>(tourEngine.idle);
  const hadFirstRun = useRef(false);
  useEffect(() => {
    if (tourRequest > 0) setTour(tourEngine.start());
  }, [tourRequest]);
  const totalTour = TOUR_STEPS.length;
  const endTour = useCallback((to: "done" | "skipped") => {
    tourEngine.saveTourStatus(to);
    setTour(tourEngine.idle());
  }, []);
  const tourNext = useCallback(() => (tour.index >= totalTour - 1 ? endTour("done") : setTour((t) => tourEngine.next(t, totalTour))), [tour.index, totalTour, endTour]);
  const tourPrev = useCallback(() => setTour((t) => tourEngine.prev(t)), []);
  const tourSkip = useCallback(() => endTour("skipped"), [endTour]);
  // barre latérale réduite en icônes (⌘B / ⌘\) et sections repliées : mémorisées
  const [collapsed, setCollapsed] = usePref<boolean>("vk.side.collapsed", false);
  const [folded, setFolded] = usePref<string[]>("vk.nav.folded", []);
  const [opening, setOpening] = useState<string | null>(null);
  const [sideAnim, setSideAnim] = useState(false);
  const animTimer = useRef<number | undefined>(undefined);
  const toggleSide = useCallback(() => {
    setCollapsed((c) => !c);
    setSideAnim(true);
    window.clearTimeout(animTimer.current);
    animTimer.current = window.setTimeout(() => setSideAnim(false), 260);
  }, [setCollapsed]);
  const toggleSection = (id: string) => {
    setOpening(folded.includes(id) ? id : null);
    setFolded((f) => toggleIn(f, id));
  };

  useEffect(() => installSpotlight(), []);

  const screenRef = useRef(screen);
  screenRef.current = screen;
  const clearFocusJob = useCallback(() => setFocusJobId(null), []);
  const go = useCallback(
    (s: ScreenId, opts?: { jobId?: string; fromHowto?: HowtoReturn }) => {
      if (s !== screenRef.current) {
        fxSweep();
        if (s === "home" || s === "search") {
          setVisitKeys((k) => ({ ...k, [s]: k[s] + 1 }));
        }
      }
      if (opts?.fromHowto) {
        setHowtoReturn(opts.fromHowto);
        setHowtoStep(opts.fromHowto.stepIndex);
      } else if (s === "howto") {
        setHowtoReturn(null);
      }
      setScreen(s);
      if (s === "home") setMountedHome(true);
      if (s === "search") setMountedSearch(true);
      setFocusJobId(opts?.jobId ?? null);
    },
    [],
  );

  // Navigation déclenchée par le Tray ou le raccourci global de capture rapide.
  useEffect(() => {
    if (!isTauri()) return;
    let un: (() => void) | undefined;
    let gone = false;
    import("@tauri-apps/api/event").then(({ listen }) =>
      listen<string>("vk-navigate", (ev) => {
        if (PAGES.some((p) => p.id === ev.payload)) go(ev.payload);
      }).then((u) => (gone ? u() : (un = u))),
    );
    return () => {
      gone = true;
      un?.();
    };
  }, [go]);

  // Glisser-déposer global Tauri : actif sur tous les écrans (hors `Drop` qui gère son ciblage coffre).
  useEffect(() => {
    if (!isTauri() || !b) return;
    let un: (() => void) | undefined;
    let gone = false;
    import("@tauri-apps/api/webview").then(({ getCurrentWebview }) =>
      getCurrentWebview()
        .onDragDropEvent((e) => {
          if (screenRef.current === "drop") return;
          const p = e.payload;
          if (p.type === "enter" || p.type === "over") {
            setGlobalDrag(true);
            setHover(true);
          } else if (p.type === "drop") {
            setGlobalDrag(false);
            setHover(false);
            fxRipple("drop", p.position.x / devicePixelRatio, p.position.y / devicePixelRatio);
            b.submitPaths(p.paths)
              .then((report) => {
                const fb = dropReportFeedback(report);
                toast(fb.text, fb.level);
              })
              .catch((err) => toast(String(err), "warn"));
          } else {
            setGlobalDrag(false);
            setHover(false);
          }
        })
        .then((u) => (gone ? u() : (un = u))),
    );
    return () => {
      gone = true;
      un?.();
      setGlobalDrag(false);
    };
  }, [b, setHover, toast]);

  useEffect(() => {
    try {
      localStorage.setItem("vk.screen", JSON.stringify(screen));
      localStorage.setItem("vk.ascii", JSON.stringify(ascii));
    } catch {
      /* stockage indisponible : préférence non mémorisée */
    }
  }, [screen, ascii]);

  const { centerOpen, openCenter, closeCenter } = notif;
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const mod = e.metaKey || e.ctrlKey;
      const inField = e.target instanceof HTMLElement && ["INPUT", "TEXTAREA", "SELECT"].includes(e.target.tagName);
      if (isSidebarToggle(e)) {
        e.preventDefault();
        toggleSide();
      } else if (mod && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setPalette((p) => !p);
      } else if (mod && e.shiftKey && e.key.toLowerCase() === "n") {
        e.preventDefault();
        if (centerOpen) closeCenter();
        else openCenter();
      } else if (mod && e.shiftKey && e.key.toLowerCase() === "p") {
        e.preventDefault();
        b?.setPause({ scope: "global" }, !globalPaused);
      } else if (mod && !e.shiftKey && !e.altKey) {
        const key = e.key.toLowerCase();
        // Laisse ⌘F natif libre dans les champs de saisie (sauf hors champ).
        if (key === "f" && inField) return;
        const p = PAGES.find((x) => x.key === key);
        if (p) {
          e.preventDefault();
          go(p.id);
        }
      } else if (e.key === "Escape") setPalette(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [b, globalPaused, go, centerOpen, openCenter, closeCenter, toggleSide]);

  const tokensToday = status?.providers.reduce((a, p) => a + p.tokens_today, 0) ?? 0;
  const costToday = status?.providers.reduce((a, p) => a + p.cost_today, 0) ?? 0;
  const review = status ? (status.counts.needs_review ?? 0) : jobs.filter((j) => j.state === "needs_review").length;
  const running = status
    ? (status.counts.running ?? 0) + (status.counts.queued ?? 0)
    : jobs.filter((j) => j.state === "running" || j.state === "queued").length;
  const { page, section } = findPage(screen);
  const Current = page.C;
  // un onglet (Machine, Sécurité) allume son parent dans le menu
  const menuId = page.parent ?? page.id;
  const tabs = tabsOf(page.id);
  const head = tabs[0] ?? page;
  const firstRun = status !== null && status.vaults.length === 0;
  useEffect(() => {
    if (firstRun) {
      hadFirstRun.current = true;
      if (screen !== "onboarding") setScreen("onboarding");
    } else if (hadFirstRun.current && screen !== "onboarding") {
      hadFirstRun.current = false;
      if (tourEngine.loadTourStatus() === null) setTour(tourEngine.start());
    }
  }, [firstRun, screen]);
  // Pré-chauffe discrète du fond gravure de Recherche après démarrage pour un accès instantané.
  useEffect(() => {
    if (!ready || firstRun || mountedSearch) return;
    const w = window as Window & {
      requestIdleCallback?: (cb: () => void, opts?: { timeout: number }) => number;
      cancelIdleCallback?: (id: number) => void;
    };
    if (typeof w.requestIdleCallback === "function") {
      const id = w.requestIdleCallback(() => setMountedSearch(true), { timeout: 600 });
      return () => w.cancelIdleCallback?.(id);
    }
    const id = window.setTimeout(() => setMountedSearch(true), 180);
    return () => window.clearTimeout(id);
  }, [ready, firstRun, mountedSearch]);
  useEffect(() => {
    if (page.id === "home") setMountedHome(true);
    if (page.id === "search") setMountedSearch(true);
    if (contentRef.current) contentRef.current.scrollTop = 0;
  }, [page.id]);
  const counts: Record<string, number> = { review, queue: running };

  // le surlignage de l'élément actif glisse d'une entrée à l'autre (au lieu de sauter)
  const sideScroll = useRef<HTMLDivElement>(null);
  const [glide, setGlide] = useState<{ x: number; y: number; w: number; h: number } | null>(null);
  useLayoutEffect(() => {
    const box = sideScroll.current;
    const el = box?.querySelector<HTMLElement>(".nav.active");
    setGlide(el ? { x: el.offsetLeft, y: el.offsetTop, w: el.offsetWidth, h: el.offsetHeight } : null);
  }, [menuId, collapsed, folded]);

  const renderSection = (s: Section) => {
    const isFolded = folded.includes(s.id);
    const pages = visiblePages(s.pages, isFolded, menuId, collapsed);
    const listId = `nav-${s.id}`;
    return (
      <div key={s.id} className="nav-section" role="group" aria-label={s.label || (s.foot ? "Réglages" : "Essentiel")}>
        {s.label && (
          <button className="nav-head" aria-expanded={!isFolded} aria-controls={listId} onClick={() => toggleSection(s.id)} title={isFolded ? "Déplier la section" : "Replier la section"}>
            {s.label}
            <Icon name="chevron" size={12} className="chev" />
          </button>
        )}
        <div id={listId} className={`nav-pages${opening === s.id ? " opening" : ""}`} onAnimationEnd={() => setOpening(null)}>
          {pages.map((p) => (
            <button
              key={p.id}
              className={`nav ${menuId === p.id ? "active" : ""}`}
              onClick={() => go(p.id)}
              aria-current={menuId === p.id ? "page" : undefined}
              aria-label={collapsed ? `${p.label}${counts[p.id] ? ` (${counts[p.id]})` : ""}` : undefined}
              title={p.key && !collapsed ? `⌘${p.key.toUpperCase()}` : undefined}
            >
              <Icon name={p.icon} size={16} className="glyph" />
              <span className="label">{p.label}</span>
              {!!counts[p.id] && <span className="badge">{counts[p.id]}</span>}
              {collapsed && (
                <span className="nav-tip" aria-hidden="true">
                  {p.label}
                  {!!counts[p.id] && <span className="badge">{counts[p.id]}</span>}
                  {p.key && <span className="kbd">⌘{p.key.toUpperCase()}</span>}
                </span>
              )}
            </button>
          ))}
        </div>
      </div>
    );
  };

  const fullCanvasScreen = screen === "home" || screen === "search";

  if (recovery) {
    return (
      <>
        <RecoveryView recovery={recovery} b={b} onRecovered={retryStartup} />
        <Toasts />
      </>
    );
  }

  return (
    <>
      <AsciiBackground state={scene} enabled={ascii} suspended={fullCanvasScreen} />
      {liquidGlass && !fullCanvasScreen && <Grain />}
      <div className={`shell${collapsed ? " side-collapsed" : ""}${sideAnim ? " side-anim" : ""}${tour.status === "active" ? " tour-active" : ""}`}>
        <header className="topbar" data-tauri-drag-region>
          <div className="brand" data-tauri-drag-region>
            <Logo size={22} />
            <span className="brand-word">Synapse</span>
          </div>
          <button
            className="btn btn-ghost side-toggle"
            onClick={toggleSide}
            aria-pressed={collapsed}
            aria-label={collapsed ? "Déplier la barre latérale" : "Réduire la barre latérale"}
            title={`${collapsed ? "Déplier" : "Réduire"} la barre latérale (⌘B)`}
          >
            <Icon name="sidebar" size={17} />
          </button>
          <div className="top-dock" role="toolbar" aria-label="Outils">
            <div className="top-stats" aria-live="polite">
              <span className={running ? "live" : ""} title="Jobs en attente et estimation">
                <i className="live-dot" aria-hidden="true" />
                {status ? `${status.pending_jobs} en attente ≈ ${fmtTokens(status.pending_tokens)} tok` : "…"}
              </span>
            </div>
            <span className="dock-sep" aria-hidden="true" />
            <Bell />
            <button className="btn btn-ghost search-btn" data-tour="palette" onClick={() => setPalette(true)} title="Palette de commandes (⌘K)">
              <Icon name="search" size={15} />
              Commandes <span className="kbd">⌘K</span>
            </button>
            <button className={`btn ${globalPaused ? "btn-warn" : ""}`} onClick={() => b?.setPause({ scope: "global" }, !globalPaused)} title="Pause dans la fenêtre (⌘/Ctrl+Shift+P)">
              <Icon name={globalPaused ? "play" : "pause"} size={15} />
              {globalPaused ? "Reprendre" : "Pause"}
            </button>
          </div>
        </header>

        <nav className="sidebar" aria-label="Écrans" data-tour="nav">
          <div className={`side-scroll${glide ? " gliding" : ""}`} ref={sideScroll}>
            <span
              className="nav-glider"
              aria-hidden="true"
              style={glide ? { width: glide.w, height: glide.h, transform: `translate(${glide.x}px, ${glide.y}px)` } : { opacity: 0 }}
            />
            {SECTIONS.filter((s) => !s.foot).map(renderSection)}
          </div>
          <div className="sidebar-foot">
            <div className="usage-card" title="Tokens et coût estimé aujourd'hui" aria-hidden={collapsed}>
              <div className="l">
                <span>Aujourd'hui</span>
                <span>{fmtCost(costToday)}</span>
              </div>
              <div className="v">
                {fmtTokens(tokensToday)} <small>tokens</small>
              </div>
            </div>
            {SECTIONS.filter((s) => s.foot).map(renderSection)}
          </div>
        </nav>

        <main className="content" ref={contentRef}>
          {startupError && (
            <div className="callout warn" role="alert">
              <p>{ready ? "Actualisation impossible" : "Démarrage impossible"} — {startupError}</p>
              <button type="button" className="btn btn-sm" onClick={retryStartup}>Réessayer</button>
            </div>
          )}
          {status && status.profile_errors.length > 0 && (
            <ul className="callout warn" role="alert">
              {status.profile_errors.map((message, index) => <li key={index}>{message}</li>)}
            </ul>
          )}
          {(!startupError || ready) && (
            firstRun && screen !== "onboarding" ? (
              <ScreenBoundary key="onboarding">
                <Suspense fallback={<LoadingBlock label="Chargement de la configuration guidée…" rows={3} />}>
                  <div className="page" data-screen-ready="onboarding">
                    <Onboarding go={go} ascii={ascii} setAscii={setAscii} liquidGlass={liquidGlass} setLiquidGlass={setLiquidGlass} />
                  </div>
                </Suspense>
              </ScreenBoundary>
            ) : (
              <>
                {mountedHome && (
                  <div
                    className="page page-canvas"
                    hidden={page.id !== "home"}
                    aria-hidden={page.id !== "home" || undefined}
                    data-screen-ready={page.id === "home" ? "home" : undefined}
                  >
                    <ScreenBoundary>
                      <Dashboard
                        go={go}
                        ascii={ascii}
                        setAscii={setAscii}
                        liquidGlass={liquidGlass}
                        setLiquidGlass={setLiquidGlass}
                        active={page.id === "home"}
                        visitKey={visitKeys.home}
                      />
                    </ScreenBoundary>
                  </div>
                )}
                {mountedSearch && (
                  <div
                    className="page"
                    hidden={page.id !== "search"}
                    aria-hidden={page.id !== "search" || undefined}
                    data-screen-ready={page.id === "search" ? "search" : undefined}
                  >
                    <ScreenBoundary>
                      <Search
                        go={go}
                        ascii={ascii}
                        setAscii={setAscii}
                        liquidGlass={liquidGlass}
                        setLiquidGlass={setLiquidGlass}
                        active={page.id === "search"}
                        visitKey={visitKeys.search}
                      />
                    </ScreenBoundary>
                  </div>
                )}
                {page.id !== "home" && page.id !== "search" && (
                  <div className="page" data-screen-ready={page.id}>
                    {page.id !== "onboarding" && (
                      <header className={`page-head${tabs.length ? " has-tabs" : ""}`} data-tour="page-head">
                        <div>
                          {(section.label || section.foot) && (
                            <span className="page-eyebrow">
                              <Decode text={section.label || "Système"} />
                            </span>
                          )}
                          <h1>
                            <Decode text={head.label} />
                          </h1>
                          <p>{page.blurb}</p>
                        </div>
                        {tabs.length > 0 && (
                          <div className="page-tabs" role="tablist" aria-label={`Sections de ${head.label}`}>
                            {tabs.map((t) => (
                              <button key={t.id} role="tab" aria-selected={t.id === page.id} className={`page-tab${t.id === page.id ? " on" : ""}`} onClick={() => go(t.id)}>
                                {t.tab ?? t.label}
                              </button>
                            ))}
                          </div>
                        )}
                      </header>
                    )}
                    <ScreenBoundary key={page.id}>
                      <Suspense fallback={<LoadingBlock label="Chargement de la section…" rows={3} />}>
                        <div className="page-body" key={page.id}>
                          <Current
                            go={go}
                            ascii={ascii}
                            setAscii={setAscii}
                            liquidGlass={liquidGlass}
                            setLiquidGlass={setLiquidGlass}
                            focusJobId={focusJobId}
                            clearFocusJob={clearFocusJob}
                            howtoStep={howtoStep}
                          />
                        </div>
                      </Suspense>
                    </ScreenBoundary>
                  </div>
                )}
              </>
            )
          )}
        </main>
        <div className="frame-marks" aria-hidden="true" />
        <Ticker />
      </div>
      {howtoReturn && page.id !== "howto" && !firstRun && tour.status !== "active" && (
        <div className="howto-return" role="region" aria-label="Retour au guide Comment ça marche">
          <button type="button" className="howto-return-go" onClick={() => go("howto")}>
            <span className="howto-return-arrow" aria-hidden="true">
              ←
            </span>
            <span>Revenir à « Comment ça marche »</span>
            <span className="howto-return-meta">
              {howtoReturn.stepIndex + 1}/{howtoReturn.total} · {howtoReturn.stepTitle}
            </span>
          </button>
          <button
            type="button"
            className="howto-return-close"
            aria-label="Masquer le retour au guide"
            title="Masquer"
            onClick={() => setHowtoReturn(null)}
          >
            ✕
          </button>
        </div>
      )}
      {globalDrag && (
        <div className="global-drop" aria-hidden="true">
          <Logo size={48} />
          <b>Lâche tes fichiers ici</b>
          <span>Ils seront ingérés et aiguillés automatiquement vers le bon coffre.</span>
        </div>
      )}
      <Toasts />
      <NotificationCenter go={go} />
      {palette && <Palette onClose={() => setPalette(false)} go={go} liquidGlass={liquidGlass} setLiquidGlass={setLiquidGlass} />}
      {tour.status === "active" && <Tour index={tour.index} onNext={tourNext} onPrev={tourPrev} onSkip={tourSkip} go={go} />}
      <Splash />
    </>
  );
}
