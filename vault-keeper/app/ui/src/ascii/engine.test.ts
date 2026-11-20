import { describe, expect, it } from "vitest";
import { DEFAULT_STATE, RAMP, cell, frame, frameInterval, glyph, noise3, params } from "./engine";

describe("moteur ASCII", () => {
  it("bruit déterministe et borné", () => {
    for (let i = 0; i < 200; i++) {
      const v = noise3(i * 0.37, i * 0.11, i * 0.07);
      expect(v).toBeGreaterThanOrEqual(0);
      expect(v).toBeLessThanOrEqual(1);
      expect(noise3(i * 0.37, i * 0.11, i * 0.07)).toBe(v);
    }
  });

  it("glyphes dans la rampe", () => {
    expect(glyph(0)).toBe(" ");
    expect(glyph(1)).toBe(RAMP[RAMP.length - 1]);
  });

  it("la pause fige l'image", () => {
    const s = { ...DEFAULT_STATE, mode: "pause" as const };
    expect(frame(20, 5, 1, s)).toEqual(frame(20, 5, 9, s));
    expect(frameInterval("pause", false, false)).toBe(Infinity);
    expect(frameInterval("idle", true, false)).toBe(Infinity);
    expect(frameInterval("idle", false, false)).toBeCloseTo(1000 / 30);
    expect(frameInterval("idle", false, true)).toBeGreaterThan(1000 / 30);
  });

  it("la densité croît avec les jobs actifs, le flux avec les tokens/s", () => {
    expect(params({ ...DEFAULT_STATE, mode: "ingest", activeJobs: 10 }).density).toBeGreaterThan(params({ ...DEFAULT_STATE, mode: "ingest", activeJobs: 0 }).density);
    expect(params({ ...DEFAULT_STATE, mode: "llm", tokensPerSec: 200 }).flow).toBeGreaterThan(params({ ...DEFAULT_STATE, mode: "llm", tokensPerSec: 10 }).flow);
  });

  it("une onde part du centre après un nouveau job", () => {
    const s = { ...DEFAULT_STATE, pulseAt: 1000 };
    const centreAvant = cell(40, 12, 80, 24, 0.9, s);
    const anneau = cell(40, 12, 80, 24, 1.0, s);
    expect(anneau).toBeGreaterThanOrEqual(centreAvant);
  });
});
