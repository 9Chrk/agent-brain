import { describe, expect, it } from "vitest";
import { demoBackend } from "./index";

describe("backend de démo", () => {
  it("scénario normal : volumes et états attendus", async () => {
    const b = demoBackend("?scenario=normal");
    const s = await b.status();
    expect(s.vaults.map(([id]) => id)).toEqual(["etude", "perso", "travail"]);
    expect(s.counts.queued).toBe(900);
    expect(s.counts.running).toBe(90);
    expect(s.counts.failed).toBe(200);
    expect(s.pending_tokens).toBeGreaterThan(14_000_000);
    expect(s.pending_tokens).toBeLessThan(16_000_000);
    const failed = await b.listJobs("failed", 500);
    expect(failed.some((j) => j.last_error?.includes("Leptonica"))).toBe(true);
    expect(failed.some((j) => j.last_error === "Cours10.pdf : PDF illisible (PDF error: failed parsing cross reference table: invalid start value)")).toBe(true);
    const hits = await b.searchNotes("groupes", undefined, 10);
    expect(hits.length).toBeGreaterThan(0);
    expect(hits[0].snippet).toContain(">>> ");
  });

  it("scénario empty : tout est vide", async () => {
    const b = demoBackend("?scenario=empty");
    expect(await b.listJobs()).toEqual([]);
    expect(await b.history()).toEqual([]);
    expect((await b.status()).vaults.length).toBe(3);
    expect((await b.lint("etude")).notes).toBe(0);
    expect((await demoBackend("?scenario=empty&vaults=0").status()).vaults).toEqual([]);
  });

  it("scénario many : 3000 notes, 1500 tâches, 500 entrées d'historique", async () => {
    const b = demoBackend("?scenario=many");
    expect((await b.listJobs(undefined, 5000)).length).toBe(1500);
    expect((await b.history(1000)).length).toBe(500);
    const total = (await Promise.all(["etude", "perso", "travail"].map((v) => b.lint(v)))).reduce((n, l) => n + l.notes, 0);
    expect(total).toBeGreaterThanOrEqual(3000);
  });

  it("scénario long : noms de 120 caractères, erreurs de 2000", async () => {
    const b = demoBackend("?scenario=long");
    const jobs = await b.listJobs(undefined, 500);
    expect(jobs.some((j) => j.source.name.length === 120)).toBe(true);
    expect(jobs.some((j) => j.last_error?.length === 2000)).toBe(true);
  });

  it("scénario errors : rejets sur plusieurs méthodes", async () => {
    const b = demoBackend("?scenario=errors");
    await expect(b.retry("x")).rejects.toBeTruthy();
    await expect(b.testProvider("ollama")).rejects.toContain("connexion refusée");
    await expect(b.lint("travail")).rejects.toContain("introuvable");
    expect((await b.vaultsHealth()).some((v) => !v.exists)).toBe(true);
  });

  it("scénario avalanche : les 8 premiers jobs sont des échecs, moteur en pause, échecs émis en continu", async () => {
    {
      const b = demoBackend("?scenario=avalanche");
      const s = await b.status();
      expect(s.counts.queued).toBe(900);
      expect(s.counts.running).toBe(90);
      expect(s.counts.failed).toBe(210);
      expect(s.paused.some((p) => p.scope === "global")).toBe(true);
      const jobs = await b.listJobs(undefined, 300);
      expect(jobs.slice(0, 12).every((j) => j.state === "failed")).toBe(true);
      expect(jobs.slice(0, 8).every((j) => (j.last_error?.length ?? 0) > 60)).toBe(true);
      const names = jobs.slice(0, 17).map((j) => j.source.name);
      expect(names).toContain("Cours15.pdf");
      expect(names).toContain("TP8.pdf");
      expect(names).toContain("Séance_4_tp_3.pdf");
      expect(jobs.some((j) => j.last_error?.includes("Leptonica"))).toBe(true);
      expect(jobs.some((j) => j.last_error === "Cours10.pdf : PDF illisible (PDF error: failed parsing cross reference table: invalid start value)")).toBe(true);
      const seen: string[] = [];
      const off = await b.onEvent((e) => seen.push(e.type === "log" ? `log:${e.message}` : e.type));
      await new Promise((r) => setTimeout(r, 4700)); // 2 ticks (~2,2 s) en temps réel
      expect(seen.filter((x) => x.startsWith("log:Échec : ")).length).toBeGreaterThanOrEqual(2);
      expect((await b.listJobs(undefined, 8)).every((j) => j.state === "failed")).toBe(true);
      off();
    }
  }, 15_000);

  it("les mutations changent l'état et émettent des événements", async () => {
    const b = demoBackend("?scenario=normal");
    const seen: string[] = [];
    const off = await b.onEvent((e) => seen.push(e.type));
    const [r] = await b.listJobs("needs_review", 1);
    const plan = await b.planOf(r.id);
    expect(plan?.ops.length).toBeGreaterThan(0);
    expect((await b.preview(r.id)).length).toBe(plan!.ops.length);
    await b.approve(r.id);
    expect((await b.listJobs("applied", 1000)).some((j) => j.id === r.id)).toBe(true);
    expect((await b.history(5))[0].job_id).toBe(r.id);
    expect(seen).toContain("job_updated");
    off();
  });
});
