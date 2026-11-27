import { describe, expect, it } from "vitest";
import { makeFailedJobs } from "../../ipc/fixtures/failures";
import { coalesce, dropToast, isNewFailure, pruneToasts, toastDetail, toastTitle, type Incoming, type Toast } from "./burst";
import type { MaybeAcked } from "./group";

const inc = (i: number, key = "rule:ocr_pdf", title = "OCR impossible"): Incoming =>
  ({ id: `n${i}`, key, title, fileName: `Cours${i}.pdf` });

describe("coalesce", () => {
  it("12 échecs même clé en < 2 s → 1 toast « 12 échecs »", () => {
    let ts: Toast[] = [];
    for (let i = 0; i < 12; i++) ts = coalesce(ts, [inc(i)], 1000 + i * 100);
    expect(ts).toHaveLength(1);
    expect(toastTitle(ts[0])).toBe("12 échecs · OCR impossible");
    expect(toastDetail(ts[0])).toBe("Cours0.pdf, Cours1.pdf, +10");
  });

  it("un seul → « Échec · titre »", () => {
    const ts = coalesce([], [inc(1)], 0);
    expect(toastTitle(ts[0])).toBe("Échec · OCR impossible");
    expect(toastDetail(ts[0])).toBe("Cours1.pdf");
  });

  it("clé différente → 2ᵉ toast", () => {
    const ts = coalesce(coalesce([], [inc(1)], 0), [inc(2, "rule:pdf_broken", "PDF illisible")], 100);
    expect(ts.map((t) => t.key)).toEqual(["rule:ocr_pdf", "rule:pdf_broken"]);
  });

  it("> 3 → débordement « + N autres notifications »", () => {
    let ts: Toast[] = [];
    for (let k = 0; k < 4; k++) ts = coalesce(ts, [inc(k, `k${k}`, `T${k}`)], k);
    expect(ts).toHaveLength(3);
    expect(ts[2].kind).toBe("overflow");
    expect(toastTitle(ts[2])).toBe("+ 2 autres notifications");
    ts = coalesce(ts, [inc(9, "k9", "T9"), inc(10, "k0", "T0")], 10);
    expect(ts).toHaveLength(3);
    expect(toastTitle(ts[2])).toBe("+ 3 autres notifications");
    expect(toastDetail(ts[2])).toBe("");
  });

  it("hors fenêtre → nouveau toast", () => {
    const a = coalesce([], [inc(1)], 0);
    const b = coalesce(a, [inc(2)], 2500);
    expect(b).toHaveLength(2);
    expect(b.every((t) => t.count === 1)).toBe(true);
  });

  it("ne mute pas l'entrée", () => {
    const a = coalesce([], [inc(1)], 0);
    const snap = JSON.stringify(a);
    coalesce(a, [inc(2)], 100);
    expect(JSON.stringify(a)).toBe(snap);
  });
});

describe("expiration", () => {
  it("pruneToasts / dropToast", () => {
    const ts = coalesce(coalesce([], [inc(1, "a", "A")], 0), [inc(2, "b", "B")], 4000);
    expect(pruneToasts(ts, 5500).map((t) => t.key)).toEqual(["b"]);
    expect(dropToast(ts, ts[0].id)).toHaveLength(1);
  });
});

describe("isNewFailure", () => {
  const [failed] = makeFailedJobs(1) as MaybeAcked[];
  const queued = { ...failed, state: "queued" } as MaybeAcked;
  it("transition vers failed seulement", () => {
    expect(isNewFailure(queued, failed)).toBe(true);
    expect(isNewFailure(failed, failed)).toBe(false); // ré-émission
    expect(isNewFailure(undefined, failed)).toBe(false);
    expect(isNewFailure(queued, { ...failed, acked_at: "2026-01-01T00:00:00Z" } as MaybeAcked)).toBe(false);
    expect(isNewFailure(failed, queued)).toBe(false);
  });
});
