import { describe, expect, it } from "vitest";
import { applyLiquidGlass, LIQUID_GLASS_KEY, readLiquidGlass, writeLiquidGlass } from "./material";

function memStorage(): Storage {
  const m = new Map<string, string>();
  return {
    get length() {
      return m.size;
    },
    clear: () => m.clear(),
    getItem: (k) => m.get(k) ?? null,
    key: (i) => Array.from(m.keys())[i] ?? null,
    removeItem: (k) => void m.delete(k),
    setItem: (k, v) => void m.set(k, v),
  };
}

describe("Liquid Glass (matériau)", () => {
  it("est strictement désactivé par défaut", () => {
    const s = memStorage();
    expect(readLiquidGlass(s)).toBe(false);
    s.setItem(LIQUID_GLASS_KEY, "invalid-json");
    expect(readLiquidGlass(s)).toBe(false);
    s.setItem(LIQUID_GLASS_KEY, '"true"');
    expect(readLiquidGlass(s)).toBe(false);
  });

  it("persiste l'activation et la désactivation", () => {
    const s = memStorage();
    writeLiquidGlass(true, s);
    expect(readLiquidGlass(s)).toBe(true);
    writeLiquidGlass(false, s);
    expect(readLiquidGlass(s)).toBe(false);
  });

  it("pose et retire data-material='liquid-glass' sur l'élément racine", () => {
    const el = document.createElement("html");
    applyLiquidGlass(false, el);
    expect(el.dataset.material).toBeUndefined();
    applyLiquidGlass(true, el);
    expect(el.dataset.material).toBe("liquid-glass");
    applyLiquidGlass(false, el);
    expect(el.dataset.material).toBeUndefined();
  });
});
