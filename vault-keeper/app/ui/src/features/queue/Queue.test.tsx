// @vitest-environment jsdom
import { act } from "react";
import { createRoot } from "react-dom/client";
import { describe, expect, it, vi } from "vitest";
import type { Job, JobState } from "../../ipc/api";

const state = vi.hoisted(() => ({ store: {} }));
vi.mock("../../store", () => ({ useVk: () => state.store }));

import { ACTIVE, Queue } from "./Queue";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const job = (id: string, jobState: JobState): Job => ({
  id,
  kind: "ingest",
  state: jobState,
  stage: "detect",
  source: { origin: { kind: "drop" }, name: `${id}.pdf`, path: `/tmp/${id}.pdf`, sha256: id },
  attempts: 0,
  priority: 0,
  est_tokens: 500,
  vault: "etude",
  pipeline: "default",
  last_error: null,
  created_at: "2026-11-01T00:00:00Z",
  updated_at: "2026-11-01T00:00:00Z",
  acked_at: null,
});

describe("Queue (VK-72)", () => {
  it("affiche un ancien job paused via listJobsByStates même si store.jobs ne contient que 300 jobs applied récents", async () => {
    const applied300 = Array.from({ length: 300 }, (_, i) => job(`done-${i}`, "applied"));
    const oldPaused = job("old-paused-301", "paused");
    const oldQueued = job("old-queued-302", "queued");
    const listJobsByStates = vi.fn(async (states: JobState[]) =>
      [oldPaused, oldQueued].filter((j) => states.includes(j.state)),
    );

    state.store = {
      jobs: applied300,
      status: {
        counts: { applied: 300, paused: 1, queued: 1, running: 0, waiting_budget: 0, failed: 0, needs_review: 0 },
        pending_jobs: 2,
        pending_tokens: 1000,
        paused: [],
        providers: [],
        vaults: [],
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
      lastSyncedAt: 1,
      toast: vi.fn(),
      refresh: vi.fn(),
      b: {
        listJobsByStates,
      },
    };

    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);

    try {
      await act(async () => {
        root.render(<Queue go={vi.fn()} ascii={false} setAscii={vi.fn()} />);
      });
      expect(listJobsByStates).toHaveBeenCalledWith(ACTIVE, 50, 0);
      expect(host.textContent).toContain("old-paused-301.pdf");
      expect(host.textContent).toContain("old-queued-302.pdf");

      const pausedTab = Array.from(host.querySelectorAll("button[role='tab']")).find((btn) =>
        btn.textContent?.includes("en pause"),
      ) as HTMLButtonElement | undefined;
      expect(pausedTab).toBeTruthy();

      await act(async () => {
        pausedTab!.click();
      });

      expect(listJobsByStates).toHaveBeenLastCalledWith(["paused"], 50, 0);
      expect(host.textContent).toContain("old-paused-301.pdf");
      expect(host.textContent).not.toContain("old-queued-302.pdf");
    } finally {
      act(() => root.unmount());
      host.remove();
    }
  });
});
