import { useEffect, useState } from "react";
import { AsciiBackground } from "./ascii/AsciiBackground";
import { useVk } from "./store";
import { fmtCost, fmtTokens } from "./ipc/api";
import { Dashboard } from "./features/dashboard/Dashboard";
import { Watchers } from "./features/watch/Watchers";
import { Llm } from "./features/llm/Llm";
import { Queue } from "./features/queue/Queue";
import { Review } from "./features/review/Review";
import { History } from "./features/history/History";
import { Vaults } from "./features/vaults/Vaults";
import { Rules } from "./features/rules/Rules";
import { Audit } from "./features/audit/Audit";
import { Onboarding } from "./features/onboarding/Onboarding";
import { Settings } from "./features/settings/Settings";
import { Palette } from "./components/Palette";

export const SCREENS = [
  { id: "home", label: "Accueil", key: "1", C: Dashboard },
  { id: "review", label: "Revue", key: "2", C: Review },
  { id: "history", label: "Historique", key: "-", C: History },
  { id: "queue", label: "File", key: "3", C: Queue },
  { id: "llm", label: "LLM", key: "4", C: Llm },
  { id: "watch", label: "Dossiers suivis", key: "5", C: Watchers },
  { id: "vaults", label: "Coffres", key: "6", C: Vaults },
  { id: "rules", label: "Règles", key: "7", C: Rules },
  { id: "audit", label: "Audit & Sécurité", key: "8", C: Audit },
  { id: "onboarding", label: "Configuration (QCM)", key: "9", C: Onboarding },
  { id: "settings", label: "Réglages", key: "0", C: Settings },
] as const;

export type ScreenId = (typeof SCREENS)[number]["id"];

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
  const [screen, setScreen] = useState<ScreenId>(() => readPref("vk.screen", "home"));
  const [palette, setPalette] = useState(false);
  const [ascii, setAscii] = useState<boolean>(() => readPref("vk.ascii", true));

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
      } else if (mod && !e.shiftKey) {
        const s = SCREENS.find((x) => x.key === e.key);
        if (s) {
          e.preventDefault();
          setScreen(s.id);
        }
      } else if (e.key === "Escape") setPalette(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [b, globalPaused]);

  const tokensToday = status?.providers.reduce((a, p) => a + p.tokens_today, 0) ?? 0;
  const costToday = status?.providers.reduce((a, p) => a + p.cost_today, 0) ?? 0;
  const review = jobs.filter((j) => j.state === "needs_review").length;
  const Current = (SCREENS.find((s) => s.id === screen)?.C ?? Dashboard) as (p: ScreenProps) => JSX.Element;
  const firstRun = status !== null && status.vaults.length === 0;

  return (
    <div className="shell">
      <AsciiBackground state={scene} enabled={ascii} />
      <header className="topbar">
        <div className="brand" aria-label="Vault Keeper">
          <span className="logo">▚</span> Vault Keeper
        </div>
        <div className="top-stats" aria-live="polite">
          <span title="Jobs en attente et estimation">
            {status ? `${status.pending_jobs} en attente ≈ ${fmtTokens(status.pending_tokens)} tok` : "…"}
          </span>
          <span title="Tokens et coût estimé aujourd'hui">
            aujourd'hui {fmtTokens(tokensToday)} tok · {fmtCost(costToday)}
          </span>
        </div>
        <button className={`btn ${globalPaused ? "btn-warn" : ""}`} onClick={() => b?.setPause({ scope: "global" }, !globalPaused)} title="⌘/Ctrl+Shift+P">
          {globalPaused ? "▶ Reprendre" : "⏸ Pause"}
        </button>
        <button className="btn btn-ghost" onClick={() => setPalette(true)} title="Palette de commandes">
          ⌘K
        </button>
      </header>
      <nav className="sidebar" aria-label="Écrans">
        {SCREENS.map((s) => (
          <button key={s.id} className={`nav ${screen === s.id ? "active" : ""}`} onClick={() => setScreen(s.id)} aria-current={screen === s.id}>
            <span>{s.label}</span>
            {s.id === "review" && review > 0 && <span className="badge">{review}</span>}
          </button>
        ))}
      </nav>
      <main className="content">{firstRun && screen !== "onboarding" ? <Onboarding /> : <Current go={setScreen} ascii={ascii} setAscii={setAscii} />}</main>
      {palette && <Palette onClose={() => setPalette(false)} go={setScreen} />}
    </div>
  );
}

export interface ScreenProps {
  go: (s: ScreenId) => void;
  ascii: boolean;
  setAscii: (v: boolean) => void;
}
