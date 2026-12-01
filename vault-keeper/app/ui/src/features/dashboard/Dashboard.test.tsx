// @vitest-environment jsdom
import { act } from "react";
import { createRoot } from "react-dom/client";
import { describe, expect, it, vi } from "vitest";
import type { Status, ThermalStatus } from "../../ipc/api";

const state = vi.hoisted(() => ({ store: {} }));
vi.mock("../../store", () => ({ useVk: () => state.store }));
vi.mock("../notifications/NotificationsProvider", () => ({
  useNotifications: () => ({ failures: 0, failureGroups: [], openCenter: vi.fn() }),
}));
vi.mock("./cortex/Cortex", () => ({
  Cortex: () => null,
}));

import { Dashboard } from "./Dashboard";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

describe("Dashboard (VK-03, VK-04, VK-08)", () => {
  it("affiche distinctement worker_error, watcher_errors par ID, audit_errors, tool_missing et le bridage thermique", async () => {
    const go = vi.fn();
    const status: Status = {
      counts: { running: 0, queued: 0, needs_review: 0, applied: 0 },
      pending_jobs: 0,
      pending_tokens: 0,
      paused: [],
      providers: [],
      vaults: [["etude", "~/Obsidian/ULBVault", true]],
      allowed_hosts: [],
      profile_errors: [],
      failed_open: 0,
      failed_unseen: 0,
      notif_seen_at: null,
      worker_error: "worker loop crashed: disk full",
      watcher_errors: { scans: "permission denied", downloads: "notify backend limit" },
      audit_errors: 3,
      tool_missing: 2,
    };
    const thermal: ThermalStatus = {
      mode: "balanced",
      regime: "paused",
      throttle: { max_concurrent_jobs: 0, local_llm_paused: true, local: { num_thread: null, num_ctx: null }, cooldown_ms: 0 },
      sample: null,
      cpu_load_smoothed: 95,
      reason: "batterie faible (8 %)",
      fan_speed_readable: false,
    };

    state.store = {
      b: { cortexGraph: vi.fn(async () => ({ vaults: [], nodes: [], edges: [], total_notes: 0, truncated: false, ambiguous_links: 0, unresolved_links: 0 })) },
      jobs: [],
      feed: [],
      globalPaused: false,
      status,
      thermal,
      toast: vi.fn(),
      refresh: vi.fn(),
    };

    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);

    try {
      await act(async () => {
        root.render(<Dashboard go={go} ascii={false} setAscii={vi.fn()} />);
      });

      // VK-03 : worker_error est distinct de « Au repos »
      expect(host.textContent).toContain("Moteur en erreur");
      expect(host.textContent).toContain("worker loop crashed: disk full");
      expect(host.querySelector(".hm-state")?.textContent).not.toBe("Au repos");

      // VK-04 : watcher_errors attribués par ID
      expect(host.textContent).toContain("scans");
      expect(host.textContent).toContain("permission denied");
      expect(host.textContent).toContain("downloads");
      expect(host.textContent).toContain("notify backend limit");

      // Audit errors & VK-08 tool_missing & thermique
      expect(host.textContent).toContain("3 erreurs d'écriture");
      expect(host.textContent).toContain("2 fichiers ignorés");
      expect(host.textContent).toContain("Pause thermique");
      expect(host.textContent).toContain("batterie faible (8 %)");

      // Liens actionnables
      const watchBtn = Array.from(host.querySelectorAll("button")).find((b) => b.textContent?.includes("Gérer les sources"));
      const auditBtn = Array.from(host.querySelectorAll("button")).find((b) => b.textContent?.includes("Ouvrir Sécurité"));
      const machineBtn = Array.from(host.querySelectorAll("button")).find((b) => b.textContent?.includes("Réglages Machine"));
      expect(watchBtn).toBeTruthy();
      expect(auditBtn).toBeTruthy();
      expect(machineBtn).toBeTruthy();

      await act(async () => {
        watchBtn!.click();
        auditBtn!.click();
        machineBtn!.click();
      });
      expect(go).toHaveBeenCalledWith("watch");
      expect(go).toHaveBeenCalledWith("audit");
      expect(go).toHaveBeenCalledWith("machine");
    } finally {
      act(() => root.unmount());
      host.remove();
    }
  });
});
