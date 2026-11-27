import { describe, expect, it } from "vitest";
import {
  applyDismiss, dismissMessage, ipcErrorMessage, mapLimit, needsReload, retryMessage, undoDismiss,
} from "./dismissal";
import type { Notice } from "./group";

const n = (id: string, at: number): Notice =>
  ({ id, at, level: "error", key: "k", rule: "generic", title: "T", cause: "", actions: [], raw: "" });

describe("effacement optimiste", () => {
  const all = [n("a", 30), n("b", 20), n("c", 10)];
  it("retire puis restaure dans l'ordre", () => {
    const { kept, removed } = applyDismiss(all, ["b"]);
    expect(kept.map((x) => x.id)).toEqual(["a", "c"]);
    expect(removed.map((x) => x.id)).toEqual(["b"]);
    expect(undoDismiss(kept, removed).map((x) => x.id)).toEqual(["a", "b", "c"]);
  });
  it("annulation sans doublon", () => {
    expect(undoDismiss(all, [n("a", 30)])).toHaveLength(3);
  });
  it("messages", () => {
    expect(dismissMessage(1)).toBe("1 notification effacée");
    expect(dismissMessage(204)).toBe("204 notifications effacées");
    expect(retryMessage(204, 0)).toBe("204 relances lancées");
    expect(retryMessage(200, 4)).toBe("200 relancées · 4 refusées");
    expect(retryMessage(1, 1)).toBe("1 relancée · 1 refusée");
    expect(ipcErrorMessage("effacer", new Error("boom"))).toBe("Impossible d'effacer : boom");
    expect(ipcErrorMessage("relancer", "non")).toBe("Impossible de relancer : non");
  });
  it("réconciliation", () => {
    expect(needsReload(10, 10)).toBe(false);
    expect(needsReload(11, 10)).toBe(true);
    expect(needsReload(2500, 2000)).toBe(false);
  });
});

describe("mapLimit", () => {
  it("borne la concurrence, garde l'ordre, n'échoue jamais", async () => {
    let cur = 0;
    let peak = 0;
    const res = await mapLimit(Array.from({ length: 30 }, (_, i) => i), 8, async (i) => {
      cur++; peak = Math.max(peak, cur);
      await new Promise((r) => setTimeout(r, 1));
      cur--;
      if (i === 5) throw new Error("refusé");
      return i * 2;
    });
    expect(peak).toBeLessThanOrEqual(8);
    expect(res).toHaveLength(30);
    expect(res[3]).toMatchObject({ ok: true, value: 6 });
    expect(res[5].ok).toBe(false);
    expect(res.filter((r) => !r.ok)).toHaveLength(1);
  });
  it("liste vide", async () => {
    expect(await mapLimit([], 8, async () => 1)).toEqual([]);
  });
});
