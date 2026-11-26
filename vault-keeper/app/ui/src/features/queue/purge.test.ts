import { describe, expect, it } from "vitest";
import { mockBackend } from "../../ipc/mock";
import { isPurged, purgeMessage } from "./purge";

describe("purge", () => {
  it("message de résultat", () => {
    expect(purgeMessage({ reverted: 2, kept: [], archive_removed: true, archive_note: null })).toBe(
      "Purgé : 2 écriture(s) annulée(s), archive supprimée",
    );
    expect(purgeMessage({ reverted: 0, kept: ["a.md"], archive_removed: false, archive_note: "absente" })).toContain("a.md");
  });
  it("job purgé détecté", () => {
    expect(isPurged({ state: "cancelled", last_error: "purgé (1 note(s) modifiée(s) conservée(s))" })).toBe(true);
    expect(isPurged({ state: "cancelled", last_error: null })).toBe(false);
    expect(isPurged({ state: "applied", last_error: "purgé" })).toBe(false);
  });
  it("le backend simulé annule le job purgé", async () => {
    const b = mockBackend();
    const [j] = await b.listJobs();
    const r = await b.purge(j.id);
    expect(r.archive_removed).toBe(true);
    const after = (await b.listJobs()).find((x) => x.id === j.id)!;
    expect(isPurged(after)).toBe(true);
  });
});
