import { describe, expect, it } from "vitest";
import { PAGES, SECTIONS, inMenu, tabsOf } from "./nav";

describe("navigation", () => {
  it("une seule entrée par fonction, raccourcis uniques", () => {
    const ids = PAGES.map((p) => p.id);
    expect(new Set(ids).size).toBe(ids.length);
    const shortcuts = PAGES.flatMap((p) => (p.key ? [p.key] : []));
    expect(new Set(shortcuts).size).toBe(shortcuts.length);
  });

  it("menu court : au plus 11 entrées visibles, réglages en pied", () => {
    expect(PAGES.filter(inMenu).length).toBeLessThanOrEqual(11);
    expect(SECTIONS.at(-1)?.foot).toBe(true);
  });

  it("Réglages porte Machine et Sécurité en onglets, depuis le parent comme depuis un enfant", () => {
    const ids = (id: string) => tabsOf(id).map((p) => p.id);
    expect(ids("settings")).toEqual(["settings", "machine", "audit"]);
    expect(ids("audit")).toEqual(["settings", "machine", "audit"]);
    expect(tabsOf("home")).toEqual([]);
  });

  it("chaque onglet pointe vers un parent existant", () => {
    for (const p of PAGES) if (p.parent) expect(PAGES.some((q) => q.id === p.parent), p.id).toBe(true);
  });
});
