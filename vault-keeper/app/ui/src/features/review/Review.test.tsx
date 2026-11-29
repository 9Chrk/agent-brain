// @vitest-environment jsdom
import { act } from "react";
import { createRoot } from "react-dom/client";
import { describe, expect, it, vi } from "vitest";
import type { Job, OpPreview, WritePlan } from "../../ipc/api";

const state = vi.hoisted(() => ({ store: {} }));
vi.mock("../../store", () => ({ useVk: () => state.store }));

import { Review } from "./Review";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const job = (id: string): Job => ({
  id, kind: "ingest", state: "needs_review", stage: "review",
  source: { origin: { kind: "cli" }, name: `${id}.txt`, path: null, sha256: id },
  attempts: 0, priority: 0, est_tokens: 0, vault: "coffre", pipeline: "default",
  last_error: null, created_at: "", updated_at: "", acked_at: null,
});

const plan = (id: string): WritePlan => ({
  job_id: id, vault: "coffre", ops: [], confidence: 0.5, rationale: id, provider_usage: [], base: [],
});

function waitForPreview() {
  let resolve!: (preview: OpPreview[]) => void;
  const pending = new Promise<OpPreview[]>((done) => { resolve = done; });
  return {
    pending,
    show: (id: string) => resolve([{ op: "create_note", path: `${id}.md`, before: null, after: id }]),
  };
}

describe("revue d’un plan", () => {
  it("ignore un aperçu tardif et désactive l’approbation tant que la fiche sélectionnée charge", async () => {
    const first = waitForPreview();
    const second = waitForPreview();
    const approve = vi.fn(async () => {});
    state.store = {
      jobs: [job("alpha"), job("beta")],
      toast: vi.fn(),
      refresh: vi.fn(),
      b: {
        profileJson: async () => ({ vaults: [] }),
        reviewSnapshot: async (id: string) => {
          const preview = await (id === "alpha" ? first.pending : second.pending);
          return [preview, plan(id), null, `revision-${id}`];
        },
        approve,
      },
    };
    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);
    const press = (key: string) => window.dispatchEvent(new KeyboardEvent("keydown", { key }));
    const accept = () => Array.from(host.querySelectorAll("button")).find((button) => button.textContent === "Accepter");

    try {
      await act(async () => { root.render(<Review go={vi.fn()} ascii={false} setAscii={vi.fn()} />); });
      await act(async () => { press("j"); });
      expect(accept()?.disabled).toBe(true);
      await act(async () => { press("a"); });
      expect(approve).not.toHaveBeenCalled();

      await act(async () => { second.show("beta"); });
      await act(async () => { first.show("alpha"); });
      expect(host.textContent).toContain("beta.md");
      expect(host.textContent).not.toContain("alpha.md");
      expect(accept()?.disabled).toBe(false);
      await act(async () => { press("a"); });
      expect(approve).toHaveBeenCalledExactlyOnceWith("beta", undefined, "revision-beta");
    } finally {
      act(() => root.unmount());
      host.remove();
    }
  });
});
