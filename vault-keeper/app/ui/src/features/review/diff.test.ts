import { describe, expect, it } from "vitest";
import { diffLines } from "./diff";

describe("diff", () => {
  it("création = tout ajouté", () => {
    expect(diffLines("", "a\nb").map((l) => l.kind)).toEqual(["add", "add"]);
  });
  it("ajout en fin de note", () => {
    const d = diffLines("# t\ncorps", "# t\ncorps\n\n## Ajout\nx");
    expect(d.filter((l) => l.kind === "same").length).toBe(2);
    expect(d.filter((l) => l.kind === "add").map((l) => l.text)).toEqual(["", "## Ajout", "x"]);
    expect(d.some((l) => l.kind === "del")).toBe(false);
  });
  it("modification d'une ligne", () => {
    const d = diffLines("updated: 2000\nx", "updated: 2026\nx");
    expect(d.map((l) => l.kind)).toEqual(["del", "add", "same"]);
  });
});
