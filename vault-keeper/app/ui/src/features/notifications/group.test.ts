import { describe, expect, it } from "vitest";
import { makeFailedJobs } from "../../ipc/fixtures/failures";
import {
  counterLabel, family, filterGroups, groupNotices, groupSubtitle, headline, isOpenFailure,
  levelCounts, memoGroupNotices, summarize, toNotice, truncationNote, type MaybeAcked, type Notice,
} from "./group";

const NOW = Date.UTC(2026, 0, 1, 12, 0, 0);
const mk = (id: string, key: string, title: string, at: number, fileName = `${id}.pdf`, extra: Partial<Notice> = {}): Notice => ({
  id, at, level: "error", key, rule: "generic", title, cause: "", actions: [], fileName, file: fileName, raw: "", ...extra,
});

describe("groupNotices", () => {
  it("204 OCR + 4 xref → 2 groupes, ordre, unseen, family, summarize", () => {
    const ns: Notice[] = [];
    for (let i = 0; i < 204; i++) ns.push(mk(`o${i}`, "rule:ocr_pdf", "OCR impossible", NOW - i * 1000, `C${i}.pdf`));
    for (let i = 0; i < 4; i++) ns.push(mk(`x${i}`, "rule:pdf_broken", "PDF illisible", NOW - 500 - i * 1000, `X${i}.pdf`));
    const seenAt = NOW - 11_000;
    const gs = groupNotices(ns, seenAt);
    expect(gs.map((g) => g.title)).toEqual(["OCR impossible", "PDF illisible"]);
    expect(gs[0].items).toHaveLength(204);
    expect(gs[0].unseen).toBe(11); // at > NOW-11000 : i = 0..10
    expect(gs[1].unseen).toBe(4);
    expect(gs[0].family).toBe("PDF");
    expect(summarize(gs)).toBe("OCR impossible ×204 · PDF illisible ×4");
  });

  it("groupes avec nouvelles d'abord, puis date la plus récente", () => {
    const gs = groupNotices(
      [mk("a", "k1", "A", 3000), mk("b", "k2", "B", 2000), mk("c", "k3", "C", 1000)],
      2500,
    );
    expect(gs.map((g) => g.key)).toEqual(["k1", "k2", "k3"]);
    const gs2 = groupNotices([mk("a", "k1", "A", 3000), mk("b", "k2", "B", 2000)], 2500);
    expect(gs2[0].key).toBe("k1");
    const gs3 = groupNotices([mk("a", "k1", "A", 1000), mk("b", "k2", "B", 2000)], 1500);
    expect(gs3.map((g) => g.key)).toEqual(["k2", "k1"]); // k2 a une nouvelle
    const gs4 = groupNotices([mk("a", "k1", "A", 3000), mk("b", "k2", "B", 2000)], 9999);
    expect(gs4.map((g) => g.key)).toEqual(["k1", "k2"]);
  });

  it("items triés par date décroissante", () => {
    const g = groupNotices([mk("a", "k", "T", 1), mk("b", "k", "T", 3), mk("c", "k", "T", 2)], 0)[0];
    expect(g.items.map((i) => i.id)).toEqual(["b", "c", "a"]);
  });

  it("summarize : 3 max puis « +N autres »", () => {
    const gs = groupNotices(["a", "b", "c", "d", "e"].map((k, i) => mk(k, k, k.toUpperCase(), 10 - i)), 0);
    expect(summarize(gs)).toBe("A ×1 · B ×1 · C ×1 · +2 autres");
  });

  it("mémoïsation par identité", () => {
    const m = memoGroupNotices();
    const ns = [mk("a", "k", "T", 1)];
    expect(m(ns, 0)).toBe(m(ns, 0));
    expect(m(ns, 0)).not.toBe(m(ns, 5));
  });
});

describe("libellés", () => {
  it("family", () => {
    expect(family([{ fileName: "a.pdf" }, { fileName: "b.PDF" }])).toBe("PDF");
    expect(family([{ fileName: "a.pdf" }, { fileName: "b.md" }])).toBe("fichiers");
    expect(family([{ fileName: "a" }])).toBe("fichiers");
  });
  it("headline / counterLabel / truncationNote", () => {
    expect(headline(208)).toBe("208 échecs à traiter");
    expect(headline(1)).toBe("1 échec à traiter");
    expect(counterLabel(208, 12)).toBe("208 · 12 nouvelles");
    expect(counterLabel(208, 1)).toBe("208 · 1 nouvelle");
    expect(counterLabel(208, 0)).toBe("208");
    expect(truncationNote(2500, 2000)).toBe("Les 2000 plus récents sur 2500.");
    expect(truncationNote(10, 10)).toBeNull();
  });
  it("groupSubtitle", () => {
    const items = ["Cours12.pdf", "Cours3 (6).pdf", "a.pdf", "b.pdf"].map((n, i) =>
      mk(`i${i}`, "k", "T", 10 - i, n, { vault: "etude" }));
    expect(groupSubtitle({ items, family: "PDF" })).toBe("PDF · etude · Cours12.pdf, Cours3 (6).pdf, +2");
  });
});

describe("filtres", () => {
  const ns = [mk("e1", "k1", "E", 10), mk("i1", "k2", "I", 20, "i.md", { level: "info" }),
    mk("w1", "k1", "E", 5, "w.pdf", { level: "warn" })];
  it("Erreurs = error+warn, Infos = info", () => {
    const gs = groupNotices(ns, 0);
    expect(filterGroups(gs, "info", 0).map((g) => g.key)).toEqual(["k2"]);
    expect(filterGroups(gs, "error", 0)[0].items).toHaveLength(2);
    expect(filterGroups(gs, "all", 0)).toHaveLength(2);
    expect(levelCounts(ns)).toEqual({ all: 3, error: 2, info: 1 });
  });
});

describe("jobs réels (fixture ?pannes)", () => {
  const jobs = makeFailedJobs(320, NOW);

  it("toNotice / isOpenFailure", () => {
    const n = toNotice(jobs[0]);
    expect(n.jobId).toBe("fail-0");
    expect(n.level).toBe("error");
    expect(n.file).toMatch(/ · /);
    expect(isOpenFailure(jobs[0])).toBe(true);
    expect(isOpenFailure({ ...jobs[0], acked_at: "2026-01-01T00:00:00Z" } as MaybeAcked)).toBe(false);
    expect(isOpenFailure({ ...jobs[0], state: "queued" })).toBe(false);
  });

  it("320 échecs → 7 groupes, OCR en tête, total conservé", () => {
    const gs = groupNotices(jobs.map(toNotice), 0);
    expect(gs).toHaveLength(7);
    expect(gs[0].title).toBe("OCR impossible");
    expect(gs.reduce((s, g) => s + g.items.length, 0)).toBe(320);
    expect(gs.map((g) => g.rule).sort()).toEqual(
      ["budget", "file_missing", "ocr_pdf", "pdf_broken", "provider_down", "tag_invalid", "vault_missing"]);
    expect(summarize(gs)).toMatch(/^OCR impossible ×2\d\d · /);
  });

  it("5000 échecs groupés sans lenteur", () => {
    const big = makeFailedJobs(5000, NOW).map(toNotice);
    const t = performance.now();
    const gs = groupNotices(big, 0);
    expect(gs).toHaveLength(7);
    expect(performance.now() - t).toBeLessThan(500);
  });
});
