import { describe, expect, it } from "vitest";
import type { Job } from "../../ipc/api";
import { recentDrops, splitPaths } from "./model";

describe("splitPaths", () => {
  it("découpe par ligne, retire guillemets, vides et doublons", () => {
    expect(splitPaths(' /a/b.pdf \n\n"/c d/e.md"\r\n\'/f.txt\'\n/a/b.pdf')).toEqual(["/a/b.pdf", "/c d/e.md", "/f.txt"]);
    expect(splitPaths("  \n ")).toEqual([]);
  });
});

describe("recentDrops", () => {
  const j = (id: string, kind: "drop" | "cli", at: string) =>
    ({ id, source: { origin: { kind }, path: null, name: id, sha256: "" }, created_at: at }) as unknown as Job;
  it("ne garde que les dépôts, du plus récent au plus ancien", () => {
    const out = recentDrops([j("a", "drop", "2026-01-01T10:00:00Z"), j("b", "cli", "2026-01-02T10:00:00Z"), j("c", "drop", "2026-01-03T10:00:00Z")], 5);
    expect(out.map((x) => x.id)).toEqual(["c", "a"]);
  });
  it("respecte la limite", () => {
    expect(recentDrops([j("a", "drop", "1"), j("b", "drop", "2"), j("c", "drop", "3")], 2).map((x) => x.id)).toEqual(["c", "b"]);
  });
});
