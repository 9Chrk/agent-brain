import { describe, expect, it } from "vitest";
import { mockBackend } from "../../ipc/mock";
import { isPurgePartial, isPurged, purgeMessage } from "./purge";

describe("purge", () => {
  it("message de résultat", () => {
    expect(purgeMessage({ reverted: 2, kept: [], archive_removed: true, archive_note: null, errors: [] })).toBe(
      "Purgé : 2 écriture(s) annulée(s), archive supprimée",
    );
    expect(purgeMessage({ reverted: 0, kept: ["a.md"], archive_removed: false, archive_note: "absente", errors: [] })).toContain("a.md");
  });

  it("distingue une purge terminée d'une purge en cours ou partielle", () => {
    expect(isPurged({ state: "cancelled", last_error: "purgé" })).toBe(true);
    expect(isPurged({ state: "cancelled", last_error: "purgé (archive partagée)" })).toBe(true);
    expect(isPurged({ state: "cancelled", last_error: "purgé (1 note(s) modifiée(s) conservée(s))" })).toBe(true);

    expect(isPurged({ state: "cancelled", last_error: "purge en cours" })).toBe(false);
    expect(isPurged({ state: "cancelled", last_error: "purge partielle : archive verrouillée" })).toBe(false);
    expect(isPurged({ state: "cancelled", last_error: "purgé ?" })).toBe(false);
    expect(isPurged({ state: "cancelled", last_error: null })).toBe(false);

    expect(isPurgePartial({ state: "cancelled", last_error: "purge en cours" })).toBe(true);
    expect(isPurgePartial({ state: "cancelled", last_error: "purge partielle : archive verrouillée" })).toBe(true);
    expect(isPurgePartial({ state: "cancelled", last_error: "purgé" })).toBe(false);
    expect(isPurgePartial({ state: "cancelled", last_error: "purgé (archive partagée)" })).toBe(false);
    expect(isPurgePartial({ state: "cancelled", last_error: null })).toBe(false);
  });

  it("ne classe jamais un job hors état cancelled comme purgé ou partiellement purgé", () => {
    for (const state of ["applied", "failed", "queued", "running"]) {
      expect(isPurged({ state, last_error: "purgé" })).toBe(false);
      expect(isPurged({ state, last_error: "purgé (archive partagée)" })).toBe(false);
      expect(isPurgePartial({ state, last_error: "purge en cours" })).toBe(false);
      expect(isPurgePartial({ state, last_error: "purge partielle : échec" })).toBe(false);
    }
  });

  it("le backend simulé annule le job purgé", async () => {
    const b = mockBackend();
    const [j] = await b.listJobs();
    const r = await b.purge(j.id);
    expect(r.archive_removed).toBe(true);
    const after = (await b.listJobs()).find((x) => x.id === j.id)!;
    expect(isPurged(after)).toBe(true);
    expect(isPurgePartial(after)).toBe(false);
  });
});
