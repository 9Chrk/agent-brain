import { describe, expect, it } from "vitest";
import {
  arcDash,
  arcLength,
  arcPath,
  barHeight,
  clampPct,
  formatCooldown,
  gaugeTicks,
  LEVEL,
  loadTone,
  modeLabel,
  polar,
  powerLabel,
  powerTone,
  pushCapped,
} from "./model";

const g = { cx: 100, cy: 100, r: 80 };

describe("pushCapped", () => {
  it("ajoute à droite sans muter", () => {
    const a = [1, 2];
    const b = pushCapped(a, 3, 5);
    expect(b).toEqual([1, 2, 3]);
    expect(a).toEqual([1, 2]);
  });
  it("garde les plus récents au-delà du plafond", () => {
    let l: number[] = [];
    for (let i = 0; i < 70; i++) l = pushCapped(l, i, 60);
    expect(l).toHaveLength(60);
    expect(l[0]).toBe(10);
    expect(l[59]).toBe(69);
  });
  it("plafond nul → vide", () => expect(pushCapped([1], 2, 0)).toEqual([]));
});

describe("jauge", () => {
  it("polar : 0 à gauche, 50 en haut, 100 à droite", () => {
    expect(polar(g, 0).x).toBeCloseTo(20);
    expect(polar(g, 0).y).toBeCloseTo(100);
    expect(polar(g, 50).x).toBeCloseTo(100);
    expect(polar(g, 50).y).toBeCloseTo(20);
    expect(polar(g, 100).x).toBeCloseTo(180);
  });
  it("arcPath part de la gauche vers la droite", () => {
    expect(arcPath(g)).toBe("M 20 100 A 80 80 0 0 1 180 100");
  });
  it("arcDash : offset proportionnel, borné", () => {
    const len = arcLength(g);
    expect(arcDash(g, 0).dashoffset).toBeCloseTo(len, 1);
    expect(arcDash(g, 100).dashoffset).toBe(0);
    expect(arcDash(g, 50).dashoffset).toBeCloseTo(len / 2, 1);
    expect(arcDash(g, 150).dashoffset).toBe(0);
    expect(arcDash(g, null).dashoffset).toBeCloseTo(len, 1);
  });
  it("graduations : count + 1 traits, majeurs tous les 5", () => {
    const t = gaugeTicks(g, 20, 5);
    expect(t).toHaveLength(21);
    expect(t.filter((x) => x.major)).toHaveLength(5);
    expect(t[0].pct).toBe(0);
    expect(t[20].pct).toBe(100);
  });
});

describe("libellés et tons", () => {
  it("clampPct", () => {
    expect(clampPct(-5)).toBe(0);
    expect(clampPct(120)).toBe(100);
    expect(clampPct(null)).toBeNull();
    expect(clampPct(Number.NaN)).toBeNull();
  });
  it("loadTone", () => {
    expect(loadTone(null)).toBe("muted");
    expect(loadTone(10)).toBe("accent");
    expect(loadTone(60)).toBe("warn");
    expect(loadTone(90)).toBe("danger");
  });
  it("niveaux thermiques en français", () => {
    expect(LEVEL.critical).toMatchObject({ label: "Critique", tone: "danger" });
    expect(LEVEL.unknown.tone).toBe("muted");
  });
  it("alimentation", () => {
    expect(powerLabel("ac", null)).toBe("Secteur");
    expect(powerLabel("battery", 42.4)).toBe("Batterie · 42 %");
    expect(powerTone("battery", 15)).toBe("danger");
    expect(powerTone("ac", null)).toBe("ok");
    expect(powerTone("unknown", null)).toBe("muted");
  });
  it("cooldown et modes", () => {
    expect(formatCooldown(0)).toBe("aucune");
    expect(formatCooldown(500)).toBe("500 ms");
    expect(formatCooldown(2000)).toBe("2 s");
    expect(formatCooldown(2500)).toBe("2.5 s");
    expect(modeLabel("quiet")).toBe("Silencieux");
  });
  it("barHeight", () => {
    expect(barHeight(null)).toBe(0);
    expect(barHeight(50)).toBe(0.5);
    expect(barHeight(200)).toBe(1);
  });
});
