// @vitest-environment jsdom
import { act, useEffect } from "react";
import { createRoot } from "react-dom/client";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { ScreenProps } from "./nav";

const counters = vi.hoisted(() => ({
  dashboardMounts: 0,
  dashboardUnmounts: 0,
  dashboardActive: [] as boolean[],
  searchMounts: 0,
  searchUnmounts: 0,
  searchActive: [] as boolean[],
}));

const storeState = vi.hoisted(() => ({
  store: {} as Record<string, unknown>,
}));

vi.mock("./store", () => ({ useVk: () => storeState.store }));
vi.mock("./ascii/AsciiBackground", () => ({ AsciiBackground: () => null }));
vi.mock("./components/Splash", () => ({ Splash: () => null }));
vi.mock("./components/Grain", () => ({ Grain: () => null }));
vi.mock("./components/Live", () => ({ Ticker: () => null, Toasts: () => null }));
vi.mock("./features/notifications/NotificationsProvider", () => ({
  NotificationsProvider: ({ children }: { children: unknown }) => children,
  useNotifications: () => ({ centerOpen: false, openCenter: vi.fn(), closeCenter: vi.fn(), unseen: 0, failures: 0, failureGroups: [] }),
}));
vi.mock("./features/notifications/NotificationCenter", () => ({ NotificationCenter: () => null }));
vi.mock("./features/notifications/Bell", () => ({ Bell: () => null }));
vi.mock("./features/dashboard/Dashboard", () => ({
  Dashboard: ({ active = true }: ScreenProps) => {
    useEffect(() => {
      counters.dashboardMounts++;
      return () => {
        counters.dashboardUnmounts++;
      };
    }, []);
    counters.dashboardActive.push(active);
    return <div className="hm">{active ? <h1>Ton cortex</h1> : <span>Ton cortex</span>}</div>;
  },
}));
vi.mock("./features/search/Search", () => ({
  Search: ({ active = true }: ScreenProps) => {
    useEffect(() => {
      counters.searchMounts++;
      return () => {
        counters.searchUnmounts++;
      };
    }, []);
    counters.searchActive.push(active);
    return <div className="search-screen">{active ? <h1>Rechercher</h1> : <span>Rechercher</span>}</div>;
  },
}));
vi.mock("./features/routing/Routing", () => ({
  Routing: () => <div data-test="routing-body">Aiguillage body</div>,
}));
vi.mock("./features/llm/Llm", () => ({
  Llm: () => <div data-test="llm-body">Modèles body</div>,
}));
vi.mock("./features/settings/Settings", () => ({
  Settings: () => <div data-test="settings-body">Réglages body</div>,
}));

import { App } from "./App";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

describe("Fluidité de navigation (Decode sections + keep-alive Cortex & Recherche)", () => {
  beforeEach(() => {
    localStorage.clear();
    counters.dashboardMounts = 0;
    counters.dashboardUnmounts = 0;
    counters.dashboardActive = [];
    counters.searchMounts = 0;
    counters.searchUnmounts = 0;
    counters.searchActive = [];
    storeState.store = {
      status: {
        counts: { running: 0, queued: 0, needs_review: 0, applied: 0 },
        pending_jobs: 0,
        pending_tokens: 0,
        paused: [],
        providers: [],
        vaults: [["perso", "~/Obsidian/PersonalVault", true]],
        allowed_hosts: [],
        profile_errors: [],
        failed_open: 0,
        failed_unseen: 0,
        notif_seen_at: null,
        worker_error: null,
        watcher_errors: {},
        audit_errors: 0,
        tool_missing: 0,
      },
      scene: {},
      b: { setPause: vi.fn() },
      globalPaused: false,
      jobs: [],
      tourRequest: 0,
      toast: vi.fn(),
      setHover: vi.fn(),
      startupError: null,
      retryStartup: vi.fn(),
      ready: true,
      recovery: null,
    };
  });

  it("applique Decode aux titres de sections et garde Accueil et Recherche montés sans démontage", async () => {
    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);

    const clickNav = async (label: string) => {
      const btn = Array.from(host.querySelectorAll<HTMLButtonElement>("button.nav")).find((b) => b.textContent?.trim() === label);
      expect(btn, `bouton nav « ${label} »`).toBeTruthy();
      await act(async () => {
        btn!.click();
      });
    };

    try {
      await act(async () => {
        root.render(<App />);
      });

      expect(counters.dashboardMounts).toBe(1);
      expect(counters.dashboardUnmounts).toBe(0);
      expect(host.querySelector('[data-screen-ready="home"]')).not.toBeNull();

      // Passage sur Aiguillage : titre décodé (.decode), Accueil reste monté mais caché (active=false)
      await clickNav("Aiguillage");
      expect(counters.dashboardMounts).toBe(1);
      expect(counters.dashboardUnmounts).toBe(0);
      expect(counters.dashboardActive.at(-1)).toBe(false);
      expect(host.querySelector('[data-screen-ready="home"]')).toBeNull();
      expect(host.querySelector('[data-screen-ready="routing"]')).not.toBeNull();
      const h1Routing = host.querySelector(".page-head h1 .decode");
      expect(h1Routing).not.toBeNull();
      expect(host.querySelector("h1")?.textContent).toContain("Aiguillage");

      // Passage sur Modèles : l'en-tête reste monté et décode le nouveau nom de section
      const headBefore = host.querySelector(".page-head");
      await clickNav("Modèles");
      expect(host.querySelector(".page-head")).toBe(headBefore);
      expect(host.querySelector(".page-head h1 .decode .sr-only")?.textContent).toBe("Modèles");

      // Passage sur Rechercher puis retour Accueil : aucun démontage ni sur Recherche ni sur Accueil
      await clickNav("Rechercher");
      expect(counters.searchMounts).toBe(1);
      expect(counters.searchUnmounts).toBe(0);
      expect(counters.searchActive.at(-1)).toBe(true);
      expect(host.querySelector('[data-screen-ready="search"]')).not.toBeNull();

      await clickNav("Accueil");
      expect(counters.dashboardMounts).toBe(1);
      expect(counters.dashboardUnmounts).toBe(0);
      expect(counters.dashboardActive.at(-1)).toBe(true);
      expect(counters.searchMounts).toBe(1);
      expect(counters.searchUnmounts).toBe(0);
      expect(counters.searchActive.at(-1)).toBe(false);
      expect(host.querySelectorAll("h1")).toHaveLength(1);
      expect(host.querySelector("h1")?.textContent).toContain("Ton cortex");
    } finally {
      act(() => root.unmount());
      host.remove();
    }
  });

  it("propose un retour en un clic vers « Comment ça marche » à l'étape exacte après un saut vers une section", async () => {
    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);

    try {
      await act(async () => {
        root.render(<App />);
      });

      // Ouvre Réglages puis l'onglet « Comment ça marche »
      const settingsBtn = Array.from(host.querySelectorAll<HTMLButtonElement>("button.nav")).find((b) => b.textContent?.trim() === "Réglages")!;
      await act(async () => {
        settingsBtn.click();
      });
      const howtoTab = Array.from(host.querySelectorAll<HTMLButtonElement>("button.page-tab")).find((b) => b.textContent?.trim() === "Comment ça marche")!;
      await act(async () => {
        howtoTab.click();
      });
      expect(host.querySelector('[data-screen-ready="howto"]')).not.toBeNull();

      // Sélectionne l'étape « Routage : où ça va ? » puis clique sur le lien « Aiguillage → »
      const stepBtns = host.querySelectorAll<HTMLButtonElement>(".howto-node");
      const routingStepIdx = Array.from(stepBtns).findIndex((b) => /routage/i.test(b.getAttribute("aria-label") ?? ""));
      expect(routingStepIdx).toBeGreaterThanOrEqual(0);
      await act(async () => {
        stepBtns[routingStepIdx].click();
      });
      const jumpBtn = Array.from(host.querySelectorAll<HTMLButtonElement>(".howto-where button")).find((b) => /aiguillage/i.test(b.textContent ?? ""))!;
      expect(jumpBtn).toBeTruthy();
      await act(async () => {
        jumpBtn.click();
      });

      // On est sur Aiguillage avec la pilule de retour visible
      expect(host.querySelector('[data-screen-ready="routing"]')).not.toBeNull();
      const returnPill = host.querySelector(".howto-return");
      expect(returnPill).not.toBeNull();
      expect(returnPill?.textContent).toContain("Revenir à « Comment ça marche »");
      expect(returnPill?.textContent).toContain(`${routingStepIdx + 1}/`);

      // Clic sur retour : revient sur Comment ça marche exactement à l'étape quittée et masque la pilule
      await act(async () => {
        host.querySelector<HTMLButtonElement>(".howto-return-go")!.click();
      });
      expect(host.querySelector('[data-screen-ready="howto"]')).not.toBeNull();
      expect(host.querySelector(".howto-return")).toBeNull();
      const activeStep = host.querySelector<HTMLButtonElement>('.howto-node[aria-current="step"]');
      expect(activeStep?.getAttribute("aria-label")).toMatch(/routage/i);
    } finally {
      act(() => root.unmount());
      host.remove();
    }
  });
});
