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

  it("VK-16 : lot haute confiance continue après un conflit, distingue erreur snapshot et faible confiance, et rafraîchit dans finally", async () => {
    const toast = vi.fn();
    const refresh = vi.fn();
    const approve = vi.fn(async (id: string) => {
      if (id === "j2") throw { code: "conflict", message: "le plan du job j2 a changé, rouvrir son aperçu", retryable: true };
      return job(id);
    });
    const pending = [job("j1"), job("j2"), job("j3"), job("j4"), job("j5")];
    state.store = {
      jobs: [],
      lastSyncedAt: 1,
      toast,
      refresh,
      b: {
        profileJson: async () => ({ vaults: [] }),
        listJobsByStates: vi.fn(async () => pending),
        reviewSnapshot: vi.fn(async (id: string) => {
          if (id === "j4") throw new Error("plan corrompu");
          const conf = id === "j5" ? 0.5 : 0.92;
          return [[{ op: "create_note", path: `${id}.md`, before: null, after: id }], { ...plan(id), confidence: conf }, null, `rev-${id}`];
        }),
        approve,
      },
    };
    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);

    try {
      await act(async () => { root.render(<Review go={vi.fn()} ascii={false} setAscii={vi.fn()} />); });
      const batchBtn = Array.from(host.querySelectorAll("button")).find((btn) => btn.textContent?.includes("Accepter ≥ 85 %"));
      expect(batchBtn).toBeTruthy();

      await act(async () => { batchBtn!.click(); });

      // j1, j2 (conflict) et j3 ont tous été tentés malgré l'échec de j2.
      expect(approve).toHaveBeenCalledTimes(3);
      expect(approve).toHaveBeenNthCalledWith(1, "j1", undefined, "rev-j1");
      expect(approve).toHaveBeenNthCalledWith(2, "j2", undefined, "rev-j2");
      expect(approve).toHaveBeenNthCalledWith(3, "j3", undefined, "rev-j3");
      expect(refresh).toHaveBeenCalled();

      const [summaryMsg, summaryLevel] = toast.mock.calls.at(-1)!;
      expect(summaryLevel).toBe("warn");
      expect(summaryMsg).toContain("2 plan(s) appliqué(s)");
      expect(summaryMsg).toContain("1 sous le seuil (< 85 %)");
      expect(summaryMsg).toContain("1 conflit(s) de révision");
      expect(summaryMsg).toContain("1 erreur(s)");
    } finally {
      act(() => root.unmount());
      host.remove();
    }
  });

  it("VK-60 & VK-10 : Envoyer en Inbox + raccourci 'i' passent preview.revision, proposent un rechargement sur conflit, et l'undo signale les conflits", async () => {
    const firstLoad = waitForPreview();
    const toast = vi.fn();
    const refresh = vi.fn();
    let inboxCall = 0;
    const sendToInbox = vi.fn(async (id: string, rev?: string) => {
      inboxCall++;
      if (inboxCall === 1) throw { code: "conflict", message: `le plan du job ${id} a changé (${rev})`, retryable: true };
      return job(id);
    });
    const undoJob = vi.fn(async () => ({
      reverted: 1,
      reverted_paths: ["ok.md"],
      conflicts: ["edited.md"],
      errors: [],
    }));
    let snapCount = 0;
    const reviewSnapshot = vi.fn(async (id: string) => {
      snapCount++;
      if (snapCount === 1) {
        const pv = await firstLoad.pending;
        return [pv, plan(id), null, "rev-1"];
      }
      return [[{ op: "create_note", path: `${id}.md`, before: null, after: "v2" }], plan(id), null, "rev-2"];
    });
    state.store = {
      jobs: [job("alpha")],
      lastSyncedAt: 1,
      toast,
      refresh,
      b: {
        profileJson: async () => ({ vaults: [] }),
        listJobsByStates: vi.fn(async () => [job("alpha")]),
        reviewSnapshot,
        sendToInbox,
        undoJob,
      },
    };
    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);
    const press = (key: string) => window.dispatchEvent(new KeyboardEvent("keydown", { key }));
    const inboxBtn = () => Array.from(host.querySelectorAll("button")).find((btn) => btn.textContent === "Envoyer en Inbox");

    try {
      await act(async () => { root.render(<Review go={vi.fn()} ascii={false} setAscii={vi.fn()} />); });

      // Pendant le chargement : bouton désactivé et raccourci 'i' bloqué.
      expect(inboxBtn()?.disabled).toBe(true);
      await act(async () => { press("i"); });
      expect(sendToInbox).not.toHaveBeenCalled();

      // Après chargement : 'i' envoie la révision et déclenche un conflit + bouton Recharger.
      await act(async () => { firstLoad.show("alpha"); });
      expect(inboxBtn()?.disabled).toBe(false);
      await act(async () => { press("i"); });
      expect(sendToInbox).toHaveBeenCalledWith("alpha", "rev-1");
      expect(host.textContent).toContain("Conflit de révision");

      const reloadBtn = Array.from(host.querySelectorAll("button")).find((btn) => btn.textContent === "Recharger le plan");
      expect(reloadBtn).toBeTruthy();
      await act(async () => { reloadBtn!.click(); });
      expect(reviewSnapshot).toHaveBeenCalledTimes(2);

      // Deuxième tentative réussit avec rev-2, puis l'action Annuler du toast signale le conflit UndoReport.
      await act(async () => { inboxBtn()!.click(); });
      expect(sendToInbox).toHaveBeenLastCalledWith("alpha", "rev-2");

      const okToastCall = toast.mock.calls.find(([msg, lvl]) => msg === "Envoyé en Inbox" && lvl === "ok");
      expect(okToastCall?.[2]?.label).toBe("Annuler");
      await act(async () => { okToastCall![2].run(); });

      expect(undoJob).toHaveBeenCalledWith("alpha");
      const [undoMsg, undoLvl] = toast.mock.calls.at(-1)!;
      expect(undoLvl).toBe("warn");
      expect(undoMsg).toContain("1 écriture(s) annulée(s)");
      expect(undoMsg).toContain("edited.md");
    } finally {
      act(() => root.unmount());
      host.remove();
    }
  });

  it("VK-72 : affiche un ancien job needs_review via listJobsByStates même si store.jobs est saturé par 300 jobs applied", async () => {
    const applied300 = Array.from({ length: 300 }, (_, i) => ({ ...job(`done-${i}`), state: "applied" as const }));
    const oldReview = job("old-review-301");
    const listJobsByStates = vi.fn(async () => [oldReview]);
    state.store = {
      jobs: applied300,
      lastSyncedAt: 1,
      toast: vi.fn(),
      refresh: vi.fn(),
      b: {
        profileJson: async () => ({ vaults: [] }),
        listJobsByStates,
        reviewSnapshot: vi.fn(async (id: string) => [[{ op: "create_note", path: `${id}.md`, before: null, after: "ok" }], plan(id), null, "rev"]),
      },
    };
    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);

    try {
      await act(async () => { root.render(<Review go={vi.fn()} ascii={false} setAscii={vi.fn()} />); });
      expect(listJobsByStates).toHaveBeenCalledWith(["needs_review"], 200, 0);
      expect(host.textContent).toContain("old-review-301.txt");
    } finally {
      act(() => root.unmount());
      host.remove();
    }
  });
});
