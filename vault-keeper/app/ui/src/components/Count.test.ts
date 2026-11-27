import { describe, expect, it } from "vitest";
import { tween } from "./Count";

describe("compteur qui roule", () => {
  it("part de la valeur de départ, arrive pile sur la cible, borné", () => {
    expect(tween(0, 10, 0)).toBe(0);
    expect(tween(0, 10, 1)).toBe(10);
    expect(tween(0, 10, 2)).toBe(10);
    expect(tween(10, 0, -1)).toBe(10);
  });
  it("ease-out : la moitié du temps fait plus de la moitié du chemin", () => {
    expect(tween(0, 100, 0.5)).toBeGreaterThan(50);
  });
});
