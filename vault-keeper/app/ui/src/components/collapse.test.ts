import { describe, expect, it } from "vitest";
import { isSidebarToggle, panelKey, readPref, toggleIn, visiblePages, writePref, type KvStore } from "./collapse";

const mem = (): KvStore & { m: Map<string, string> } => {
  const m = new Map<string, string>();
  return { m, getItem: (k) => m.get(k) ?? null, setItem: (k, v) => void m.set(k, v) };
};
const key = (k: string, mods: Partial<{ metaKey: boolean; ctrlKey: boolean; shiftKey: boolean; altKey: boolean }> = {}) => ({ key: k, metaKey: false, ctrlKey: false, shiftKey: false, altKey: false, ...mods });

describe("replis mémorisés", () => {
  it("lit et écrit les préférences, défaut si absent ou illisible", () => {
    const s = mem();
    expect(readPref("vk.x", true, s)).toBe(true);
    writePref("vk.x", false, s);
    expect(readPref("vk.x", true, s)).toBe(false);
    s.m.set("vk.bad", "{pas du json");
    expect(readPref("vk.bad", 3, s)).toBe(3);
    expect(readPref("vk.x", 1, null)).toBe(1);
    const broken: KvStore = { getItem: () => null, setItem: () => { throw new Error("plein"); } };
    expect(() => writePref("vk.y", 1, broken)).not.toThrow();
  });

  it("clé de panneau stable : id prioritaire, titre sans compteur ni accents", () => {
    expect(panelKey(undefined, "En attente (3)")).toBe("vk.panel.en-attente");
    expect(panelKey(undefined, "En attente (12)")).toBe(panelKey(undefined, "En attente"));
    expect(panelKey(undefined, "Hôtes autorisés")).toBe("vk.panel.hotes-autorises");
    expect(panelKey("llm-providers", "Fournisseurs")).toBe("vk.panel.llm-providers");
    expect(panelKey(undefined, "!!")).toBe("vk.panel.sans-titre");
  });

  it("raccourci ⌘B / ⌘\\ (Ctrl ailleurs), pas avec Maj ou Alt", () => {
    expect(isSidebarToggle(key("b", { metaKey: true }))).toBe(true);
    expect(isSidebarToggle(key("B", { ctrlKey: true }))).toBe(true);
    expect(isSidebarToggle(key("\\", { metaKey: true }))).toBe(true);
    expect(isSidebarToggle(key("b"))).toBe(false);
    expect(isSidebarToggle(key("b", { metaKey: true, shiftKey: true }))).toBe(false);
    expect(isSidebarToggle(key("k", { metaKey: true }))).toBe(false);
  });

  it("sections repliées : bascule sans doublon", () => {
    expect(toggleIn([], "intel")).toEqual(["intel"]);
    expect(toggleIn(["a", "intel"], "intel")).toEqual(["a"]);
  });

  it("section repliée : seule la page courante reste visible ; barre réduite : tout", () => {
    const pages = [{ id: "a" }, { id: "b" }, { id: "c", hidden: true }];
    expect(visiblePages(pages, false, "x", false).map((p) => p.id)).toEqual(["a", "b"]);
    expect(visiblePages(pages, true, "x", false)).toEqual([]);
    expect(visiblePages(pages, true, "b", false).map((p) => p.id)).toEqual(["b"]);
    expect(visiblePages(pages, true, "x", true).map((p) => p.id)).toEqual(["a", "b"]);
  });

  it("les onglets (parent) restent hors du menu", () => {
    const pages = [{ id: "settings" }, { id: "machine", parent: "settings" }];
    expect(visiblePages(pages, false, "machine", false).map((p) => p.id)).toEqual(["settings"]);
  });
});

import { tickerDuration } from "./Live";
describe("ticker", () => {
  it("lent : au moins 90 s, ~14 s par entrée", () => {
    expect(tickerDuration(0)).toBe(90);
    expect(tickerDuration(14)).toBe(196);
  });
});
