import { describe, expect, it } from "vitest";
import { advanceCarve, bootSteps, CARVE_SECONDS, FINISH_SECONDS, stamp } from "./splashSequence";

const base = { core: false, vaults: null, ready: false, pendingJobs: 0, providers: 0 };

describe("étapes de démarrage", () => {
  it("dérivées de l'état réel, dans l'ordre", () => {
    expect(bootSteps(base).map((s) => s.done)).toEqual([false, false, false, false]);
    expect(bootSteps({ ...base, core: true }).map((s) => s.done)).toEqual([true, false, false, false]);
    const all = bootSteps({ core: true, vaults: 2, ready: true, pendingJobs: 3, providers: 1 });
    expect(all.every((s) => s.done)).toBe(true);
    expect(all.map((s) => s.info)).toEqual(["", "2 coffres", "3 en attente", "1 actif"]);
  });

  it("singulier / pluriel", () => {
    expect(bootSteps({ ...base, vaults: 1 })[1].info).toBe("1 coffre");
    expect(bootSteps({ ...base, vaults: 0 })[1].info).toBe("0 coffre");
  });
});

describe("rythme de la taille", () => {
  const run = (doneRatio: number, allDone: boolean, seconds: number, p0 = 0) => {
    let p = p0;
    for (let t = 0; t < seconds; t += 1 / 60) p = advanceCarve(p, 1 / 60, doneRatio, allDone);
    return p;
  };

  it("jamais en avance sur le démarrage réel", () => {
    expect(run(0, false, 5)).toBeCloseTo(0.2);
    expect(run(0.5, false, 5)).toBeCloseTo(0.525);
    expect(run(0.75, false, 5)).toBeLessThan(1);
  });

  it("aucune attente artificielle : tout prêt d'emblée → fini en ≤ FINISH_SECONDS", () => {
    expect(run(1, true, FINISH_SECONDS + 0.02)).toBe(1);
  });

  it("prêt en cours de route : le reste est accéléré", () => {
    const mid = run(0.5, false, 0.4);
    expect(run(1, true, FINISH_SECONDS + 0.02, mid)).toBe(1);
  });

  it("monotone, bornée, tolère dt négatif", () => {
    let p = 0;
    for (let i = 0; i < 200; i++) {
      const next = advanceCarve(p, i % 7 === 0 ? -1 : 0.016, Math.min(1, i / 100), i > 150);
      expect(next).toBeGreaterThanOrEqual(p);
      expect(next).toBeLessThanOrEqual(1);
      p = next;
    }
  });

  it("vitesse naturelle ≈ CARVE_SECONDS pour la course complète", () => {
    expect(advanceCarve(0, 0.1, 1, false)).toBeCloseTo(0.1 / CARVE_SECONDS);
  });
});

describe("horodatage", () => {
  it("ms puis secondes", () => {
    expect(stamp(42)).toBe("+0042ms");
    expect(stamp(-3)).toBe("+0000ms");
    expect(stamp(1204)).toBe("+1.20s");
  });
});
