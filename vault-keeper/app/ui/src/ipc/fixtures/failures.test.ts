import { describe, expect, it } from "vitest";
import { failureCount, makeFailedJobs } from "./failures";

const NOW = Date.UTC(2026, 10, 27, 12, 0, 0);

describe("failureCount", () => {
  it("vaut 0 sans paramètre", () => {
    expect(failureCount("")).toBe(0);
    expect(failureCount("?autre=3")).toBe(0);
  });

  it("lit une valeur valide", () => {
    expect(failureCount("?pannes=320")).toBe(320);
  });

  it("vaut 0 pour une valeur invalide", () => {
    expect(failureCount("?pannes=abc")).toBe(0);
    expect(failureCount("?pannes=-5")).toBe(0);
    expect(failureCount("?pannes=1.5")).toBe(0);
    expect(failureCount("?pannes=")).toBe(0);
  });

  it("borne à 5000", () => {
    expect(failureCount("?pannes=9999")).toBe(5000);
  });
});

describe("makeFailedJobs", () => {
  const jobs = makeFailedJobs(320, NOW);

  it("produit n jobs échoués uniques", () => {
    expect(jobs).toHaveLength(320);
    expect(new Set(jobs.map((j) => j.id)).size).toBe(320);
    expect(jobs.every((j) => j.state === "failed")).toBe(true);
    expect(jobs.every((j) => j.last_error !== null)).toBe(true);
  });

  it("contient au moins 5 messages d'erreur distincts", () => {
    const kinds = new Set(jobs.map((j) => j.last_error!.split(/[:\s]/)[0]));
    expect(kinds.size).toBeGreaterThanOrEqual(5);
  });

  it("est déterministe pour un même instant", () => {
    expect(makeFailedJobs(320, NOW)).toEqual(jobs);
  });
});
