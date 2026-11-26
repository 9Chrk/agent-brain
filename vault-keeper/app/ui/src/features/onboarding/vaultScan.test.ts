import { describe, expect, it } from "vitest";
import type { VaultScan } from "../../ipc/api";
import { baseName, schemaLines, showVaultList, verdict } from "./vaultScan";

const fv = (path: string, n: number | null = 3) => ({ name: baseName(path), path, notes_estimate: n });
const sc = (kind: VaultScan["kind"], extra: Partial<VaultScan> = {}): VaultScan => ({ path: "/h/Obsidian", kind, vaults: [], truncated: false, message: null, ...extra });

describe("baseName", () => {
  it("gère / et \\ et le séparateur final", () => {
    expect(baseName("/a/b/")).toBe("b");
    expect(baseName("C:\\a\\Coffre")).toBe("Coffre");
  });
});

describe("verdict", () => {
  it("couvre tous les cas", () => {
    expect(verdict(sc("vault", { vaults: [fv("/h/Obsidian")] })).tone).toBe("ok");
    expect(verdict(sc("parent", { vaults: [fv("/h/Obsidian/A"), fv("/h/Obsidian/B")] })).title).toContain("2 coffres");
    expect(verdict(sc("parent", { vaults: [fv("/h/Obsidian/A")] })).title).toContain("1 coffre.");
    expect(verdict(sc("empty")).detail).toContain("deviendra");
    expect(verdict(sc("missing")).title).toContain("n'existe pas encore");
    expect(verdict(sc("inside_vault", { vaults: [fv("/h/Mon")] }))).toMatchObject({ tone: "warn" });
    expect(verdict(sc("invalid", { message: "Dossier illisible" }))).toMatchObject({ tone: "error", detail: "Dossier illisible" });
  });
});

describe("schemaLines", () => {
  it("dessine un parent avec ses coffres", () => {
    const l = schemaLines(sc("parent", { vaults: [fv("/h/Obsidian/Cours"), fv("/h/Obsidian/g/Perso")] }));
    expect(l[0]).toBe("Obsidian/");
    expect(l[1]).toMatch(/^├─ Cours\/ +\.obsidian ✓ coffre$/);
    expect(l[2]).toMatch(/^└─ g\/Perso\/ +\.obsidian ✓ coffre$/);
  });
  it("autres cas", () => {
    expect(schemaLines(sc("vault"))[1]).toContain("✓ coffre");
    expect(schemaLines(sc("empty"))[1]).toContain("deviendra");
    expect(schemaLines(sc("missing"))[0]).toContain("n'existe pas");
    expect(schemaLines(sc("inside_vault", { vaults: [fv("/h/Mon")] }))[1]).toContain("ton choix");
    expect(schemaLines(sc("invalid"))).toEqual([]);
  });
});

describe("showVaultList", () => {
  const parent = { typed: "~/Obsidian", scan: sc("parent", { vaults: [fv("/h/Obsidian/Cours")] }) };
  it("reste visible sur le parent ou un de ses coffres", () => {
    expect(showVaultList(parent, "~/Obsidian")).toBe(true);
    expect(showVaultList(parent, "/h/Obsidian/Cours")).toBe(true);
    expect(showVaultList(parent, "~/Autre")).toBe(false);
    expect(showVaultList(null, "~/Obsidian")).toBe(false);
  });
});
