// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import type { Backend, Event, Job } from "../../ipc/api";
import { makeFailedJobs } from "../../ipc/fixtures/failures";

const vk = vi.hoisted(() => ({ cur: null as unknown }));
vi.mock("../../store", () => ({ useVk: () => vk.cur }));

import { NotificationsProvider, useNotifications, type NotificationsCtx } from "./NotificationsProvider";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

function makeJob(id: string, state: Job["state"], last_error: string | null = null): Job {
  return {
    id,
    kind: "ingest",
    source: {
      origin: { kind: "drop" },
      path: `/Users/dev/docs/${id}.pdf`,
      name: `${id}.pdf`,
      sha256: `sha-${id}`,
    },
    vault: "etude",
    pipeline: "ingest-default",
    state,
    stage: state === "failed" ? "convert" : "detect",
    attempts: state === "failed" ? 1 : 0,
    priority: 0,
    est_tokens: 100,
    created_at: "2026-11-27T10:00:00Z",
    updated_at: "2026-11-27T10:05:00Z",
    last_error,
    acked_at: null,
  };
}

let latest: NotificationsCtx;
function Probe() {
  latest = useNotifications();
  return null;
}

let root: Root;
let host: HTMLDivElement;
const flush = () => act(async () => { await new Promise((r) => setTimeout(r, 0)); });

async function mount(opts: {
  initial?: Job[];
  jobs?: Job[];
  ackJobs?: Backend["ackJobs"];
  retry?: Backend["retry"];
}) {
  let emit: ((e: Event) => void) | null = null;
  const acks: Array<[string[], boolean]> = [];
  const retried: string[] = [];
  const initial = opts.initial ?? makeFailedJobs(3);
  const b = {
    listOpenFailures: async () => initial,
    ackJobs:
      opts.ackJobs ??
      (async (ids: string[], acked: boolean) => {
        acks.push([ids, acked]);
        return ids.length;
      }),
    markNotificationsSeen: async () => {},
    retry:
      opts.retry ??
      (async (id: string) => {
        retried.push(id);
      }),
    onEvent: async (cb: (e: Event) => void) => {
      emit = cb;
      return () => {
        emit = null;
      };
    },
  } as unknown as Backend;
  vk.cur = {
    b,
    status: { failed_open: initial.length, notif_seen_at: null, vaults: [], providers: [] },
    jobs: opts.jobs ?? [],
    feed: [],
  };
  await act(async () => {
    root.render(
      <NotificationsProvider>
        <Probe />
      </NotificationsProvider>,
    );
  });
  await flush();
  return {
    acks,
    retried,
    emit: async (e: Event) => {
      await act(async () => {
        emit?.(e);
      });
    },
  };
}

beforeEach(() => {
  host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
});
afterEach(() => {
  act(() => root.unmount());
  host.remove();
});

describe("NotificationsProvider", () => {
  it("efface localement, appelle ackJobs(true), puis restaure sur Annuler", async () => {
    const { acks } = await mount({});
    const target = latest.notices[0];
    expect(latest.notices).toHaveLength(3);

    await act(async () => {
      await latest.dismiss([target.id]);
    });
    expect(latest.notices).toHaveLength(2);
    expect(acks).toEqual([[[target.id], true]]);
    expect(latest.flash?.text).toContain("1 notification effacée");
    expect(latest.flash?.undo).toBeTypeOf("function");

    await act(async () => {
      latest.flash?.undo?.();
    });
    await flush();
    expect(acks).toEqual([
      [[target.id], true],
      [[target.id], false],
    ]);
    expect(latest.notices).toHaveLength(3);
  });

  it("restaure localement et affiche une erreur si ackJobs rejette", async () => {
    await mount({
      ackJobs: async () => {
        throw new Error("base verrouillée");
      },
    });
    const target = latest.notices[0];

    await act(async () => {
      await latest.dismiss([target.id]);
    });
    expect(latest.notices).toHaveLength(3);
    expect(latest.flash?.level).toBe("error");
    expect(latest.flash?.text).toContain("Impossible d'effacer");
    expect(latest.flash?.text).toContain("base verrouillée");
  });

  it("n'émet pas de toast si job_updated concerne un job déjà en échec", async () => {
    const existing = makeJob("j-already", "failed", "PDF illisible");
    const { emit } = await mount({ initial: [existing] });

    await emit({ type: "job_updated", job: { ...existing, updated_at: "2026-11-27T10:06:00Z" } });
    expect(latest.toasts).toHaveLength(0);
    expect(latest.notices).toHaveLength(1);
  });

  it("renotifie un job qui ré-échoue après relance", async () => {
    const j = makeJob("j-retry", "failed", "PDF illisible");
    const { emit, retried } = await mount({ initial: [j] });

    await act(async () => {
      await latest.retry([j.id]);
    });
    expect(retried).toEqual([j.id]);
    expect(latest.notices).toHaveLength(0);

    // Le moteur remet en file puis échoue à nouveau
    await emit({ type: "job_updated", job: { ...j, state: "queued", last_error: null } });
    await emit({ type: "job_updated", job: { ...j, state: "failed", last_error: "PDF illisible" } });

    expect(latest.notices).toHaveLength(1);
    expect(latest.toasts).toHaveLength(1);
    expect(latest.toasts[0].title).toBe("PDF illisible");
  });

  it("restaure uniquement les jobs dont la relance a échoué", async () => {
    const j1 = makeJob("j1", "failed", "PDF illisible");
    const j2 = makeJob("j2", "failed", "PDF illisible");
    await mount({
      initial: [j1, j2],
      retry: async (id: string) => {
        if (id === "j2") throw new Error("introuvable");
      },
    });

    await act(async () => {
      await latest.retry(["j1", "j2"]);
    });
    expect(latest.notices.map((n) => n.id)).toEqual(["j2"]);
    expect(latest.flash?.text).toBe("1 relancée · 1 refusée");
  });
});
