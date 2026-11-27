import { describe, expect, it } from "vitest";
import { DOTS, activityOrder, litDots, toneOf } from "./activity";

describe("fil d'activité (langage du cortex)", () => {
  it("ton des nœuds : vivant, à toi, budget, erreur, fini", () => {
    expect(toneOf("running")).toBe("live");
    expect(toneOf("queued")).toBe("live");
    expect(toneOf("needs_review")).toBe("await");
    expect(toneOf("waiting_budget")).toBe("warn");
    expect(toneOf("failed")).toBe("fail");
    expect(toneOf("applied")).toBe("done");
    expect(toneOf("skipped")).toBe("idle");
  });

  it("points allumés : plein si appliqué, proportionnel sinon, jamais hors bornes", () => {
    expect(litDots({ stage: "garden", state: "applied" })).toBe(DOTS);
    expect(litDots({ stage: "detect", state: "running" })).toBe(2);
    expect(litDots({ stage: "plan", state: "running" })).toBeGreaterThan(litDots({ stage: "convert", state: "running" }));
    expect(litDots({ stage: "inconnue" as never, state: "running" })).toBe(0);
    expect(litDots({ stage: "garden", state: "running" }, 10)).toBe(10);
  });

  it("ordre : vivants, puis à toi, puis le reste — stable à égalité", () => {
    const jobs = [
      { id: "a", state: "applied" as const },
      { id: "b", state: "needs_review" as const },
      { id: "c", state: "running" as const },
      { id: "d", state: "queued" as const },
    ];
    expect(activityOrder(jobs).map((j) => j.id)).toEqual(["c", "d", "b", "a"]);
  });
});
