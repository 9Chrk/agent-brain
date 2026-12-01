// @vitest-environment jsdom
import { act } from "react";
import { createRoot } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";
import { setBackend, type Backend, type Job, type StartupRecovery, type Status } from "./ipc/api";
import { VkProvider, useVk } from "./store";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

function makeStatus(pending = 1): Status {
  return {
    counts: { queued: pending },
    pending_jobs: pending,
    pending_tokens: 1000,
    paused: [],
    providers: [],
    vaults: [["etude", "~/Obsidian/ULBVault", true]],
    allowed_hosts: [],
    profile_errors: [],
    failed_open: 0,
    failed_unseen: 0,
    notif_seen_at: null,
    worker_error: null,
    watcher_errors: {},
    audit_errors: 0,
    tool_missing: 0,
  };
}

function makeJob(id: string): Job {
  return {
    id,
    kind: "ingest",
    source: { origin: { kind: "drop" }, path: `/tmp/${id}.md`, name: `${id}.md`, sha256: id },
    state: "queued",
    stage: "detect",
    attempts: 0,
    priority: 0,
    est_tokens: 100,
    vault: "etude",
    pipeline: "default",
    last_error: null,
    created_at: "2026-12-01T00:00:00Z",
    updated_at: "2026-12-01T00:00:00Z",
    acked_at: null,
  };
}

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason?: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

describe("VkProvider (VK-25 & VK-40)", () => {
  afterEach(() => {
    vi.useRealTimers();
    setBackend(null);
  });

  it("ne rejette pas une réponse IPC lente (> 5 s) lors d'un poll non chevauchant", async () => {
    vi.useFakeTimers();
    const slowStatus = deferred<Status>();
    const slowJobs = deferred<Job[]>();
    const statusMock = vi.fn().mockReturnValueOnce(slowStatus.promise).mockResolvedValue(makeStatus(2));
    const jobsMock = vi.fn().mockReturnValueOnce(slowJobs.promise).mockResolvedValue([makeJob("j2")]);

    const backend = {
      status: statusMock,
      listJobs: jobsMock,
      thermalStatus: vi.fn().mockResolvedValue(null),
      recoveryStatus: vi.fn().mockResolvedValue(null),
      onEvent: vi.fn().mockResolvedValue(() => {}),
    } as unknown as Backend;
    setBackend(backend);

    let snap: ReturnType<typeof useVk> | null = null;
    function Probe() {
      snap = useVk();
      return null;
    }

    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);

    try {
      await act(async () => {
        root.render(
          <VkProvider>
            <Probe />
          </VkProvider>,
        );
      });

      // Avance de 7 s pendant que la première requête IPC est encore en vol :
      // le poll ne doit pas lancer un second status() concurrent ni invalider le premier.
      await act(async () => {
        await vi.advanceTimersByTimeAsync(7000);
      });
      expect(statusMock).toHaveBeenCalledTimes(1);

      // Résolution tardive (> 5 s) de la première requête : l'état est bien appliqué.
      await act(async () => {
        slowStatus.resolve(makeStatus(1));
        slowJobs.resolve([makeJob("j1")]);
        await Promise.resolve();
      });

      expect(snap!.ready).toBe(true);
      expect(snap!.status?.pending_jobs).toBeGreaterThanOrEqual(1);
      expect(snap!.lastSyncedAt).not.toBeNull();
      expect(snap!.syncError).toBeNull();
    } finally {
      act(() => root.unmount());
      host.remove();
    }
  });

  it("préserve status via Promise.allSettled si listJobs échoue (et expose syncError + recovery)", async () => {
    const recoveryObj: StartupRecovery = {
      kind: "profile_parse",
      message: "syntax error line 3",
      profile_path: "/tmp/profile.toml",
      can_edit_profile: true,
    };
    const backend = {
      status: vi.fn().mockResolvedValue(makeStatus(4)),
      listJobs: vi.fn().mockRejectedValue(new Error("sqlite busy")),
      thermalStatus: vi.fn().mockResolvedValue(null),
      recoveryStatus: vi.fn().mockResolvedValue(recoveryObj),
      onEvent: vi.fn().mockResolvedValue(() => {}),
    } as unknown as Backend;
    setBackend(backend);

    let snap: ReturnType<typeof useVk> | null = null;
    function Probe() {
      snap = useVk();
      return null;
    }

    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);

    try {
      await act(async () => {
        root.render(
          <VkProvider>
            <Probe />
          </VkProvider>,
        );
      });

      expect(snap!.ready).toBe(true);
      expect(snap!.status?.pending_jobs).toBe(4);
      expect(snap!.lastSyncedAt).not.toBeNull();
      expect(snap!.syncError).toContain("sqlite busy");
      expect(snap!.startupError).toBeNull();
      expect(snap!.recovery).toEqual(recoveryObj);
    } finally {
      act(() => root.unmount());
      host.remove();
    }
  });
});
