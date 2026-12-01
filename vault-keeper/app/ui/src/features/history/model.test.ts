import { describe, expect, it } from "vitest";
import { mockBackend } from "../../ipc/mock";
import { canOpen, filesSummary, fmtDate, KIND_LABEL } from "./model";

describe("history", () => {
  it("résumé des fichiers", () => {
    expect(filesSummary({ files: [] })).toBe("aucun fichier");
    expect(filesSummary({ files: [{ vault: "etude", vault_name: "ULBVault", path: "a.md", kind: "created", reverted: false }] })).toBe("1 fichier");
    expect(
      filesSummary({
        files: [
          { vault: "etude", vault_name: "ULBVault", path: "a.md", kind: "created", reverted: true },
          { vault: "etude", vault_name: "ULBVault", path: "b.md", kind: "modified", reverted: false },
        ],
      }),
    ).toBe("2 fichiers (1 annulé)");
  });
  it("ouverture désactivée si annulé", () => {
    expect(canOpen({ reverted: true })).toBe(false);
    expect(canOpen({ reverted: false })).toBe(true);
  });
  it("libellés et dates", () => {
    expect(KIND_LABEL.moved).toBe("déplacé");
    expect(fmtDate("pas une date")).toBe("pas une date");
  });
  it("backend simulé", async () => {
    const b = mockBackend();
    const h = await b.history(50);
    expect(h.length).toBeGreaterThan(0);
    const d = await b.historyDiff(h[0].job_id, h[0].files[0].path);
    expect(d.after).not.toBeNull();
    await expect(b.openInObsidian(h[0].job_id, h[0].files[0].path)).resolves.toBeUndefined();
  });
});
