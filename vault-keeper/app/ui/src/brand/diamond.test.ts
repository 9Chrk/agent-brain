import { describe, expect, it } from "vitest";
import { diamondFrame, diamondShade } from "./diamond";

describe("diamant ASCII", () => {
  it("silhouette : couronne large, pointe en bas, trou de serrure", () => {
    expect(diamondShade(0, 0.3)).toBeGreaterThan(0); // centre de la ceinture
    expect(diamondShade(0.95, 0.3)).toBeGreaterThan(0); // la ceinture est la plus large
    expect(diamondShade(0.95, 0.05)).toBe(-1); // la table est étroite
    expect(diamondShade(0.5, 0.95)).toBe(-1); // le pavillon se referme
    expect(diamondShade(0, 0.47)).toBe(-2); // trou de serrure
  });

  it("le logo se forme : vide au départ, complet à la fin, déterministe", () => {
    const start = diamondFrame(40, 16, 0, 0).join("");
    const end = diamondFrame(40, 16, 1, 0);
    expect(start.trim()).toBe("");
    expect(end.join("").replace(/\s/g, "").length).toBeGreaterThan(200);
    expect(diamondFrame(40, 16, 1, 0)).toEqual(end);
    expect(end.every((l) => l.length <= 40)).toBe(true);
  });
});
