import { describe, expect, it } from "vitest";
import type { Job } from "../../ipc/generated/Job";
import { classify, normalize, shortPath } from "./signature";

const LEPTO =
  "tesseract : Error in pixReadStream: Pdf reading is not supported\nLeptonica Error in pixRead: pix not read: /Users/Jawad/Documents/ULB - BA2/F114 Q2/Cours12.pdf\nError during processing.";

describe("classify : une règle par message réel", () => {
  const cases: Array<[string, string]> = [
    [LEPTO, "ocr_pdf"],
    ["Leptonica Error: image file not found: /x/a.png", "ocr_pdf"],
    ["lopdf : Xref(Start) — invalid start value", "pdf_broken"],
    ["PDF illisible : cross reference table", "pdf_broken"],
    ["document chiffré", "pdf_locked"],
    ["tag avec caractères interdits : « a b »", "tag_invalid"],
    ["tag non autorisé : « machine learning » (espaces interdits)", "tag_invalid"],
    ["budget mensuel dépassé pour openai (25,00 $)", "budget"],
    ["HTTP 429 Too Many Requests", "rate_limit"],
    ["anthropic : délai dépassé après 120 s (POST /v1/messages)", "provider_down"],
    ["connection refused (os error 61)", "provider_down"],
    ["sortie LLM invalide : JSON attendu", "llm_output"],
    ["contexte trop long : 300000 tokens", "too_long"],
    ["coffre introuvable : /Users/Jawad/Obsidian/travail", "vault_missing"],
    ["fichier introuvable : /Users/Jawad/Downloads/scan-3.jpg", "file_missing"],
    ["No such file or directory (os error 2)", "file_missing"],
    ["permission refusée : /Users/x", "permission"],
    ["note modifiée depuis la planification", "conflict"],
    ["chemin refusé par le jail", "security"],
    ["No space left on device (os error 28)", "disk_full"],
  ];
  it.each(cases)("%s → %s", (msg, rule) => {
    const c = classify(msg);
    expect(c.rule).toBe(rule);
    expect(c.key).toBe(`rule:${rule}`);
  });

  it("le message Leptonica (« not found ») reste OCR impossible", () => {
    const c = classify(LEPTO + " image file not found");
    expect(c.rule).toBe("ocr_pdf");
    expect(c.title).toBe("OCR impossible");
    expect(c.actions).toEqual(["retry", "dismiss"]);
  });

  it("actions des règles à liens", () => {
    expect(classify("budget épuisé").actions).toEqual(["open_models", "retry", "dismiss"]);
    expect(classify("coffre X introuvable").actions[0]).toBe("open_vaults");
    expect(classify("accès au jail refusé").actions[0]).toBe("open_routing");
  });

  it("repli : Erreur inattendue, sans chemin, ≤ 80 car., coupé au mot", () => {
    const long = `plantage bizarre dans le module ${"mot ".repeat(40)}/Users/a/b.pdf`;
    const c = classify(long);
    expect(c.rule).toBe("generic");
    expect(c.title).toBe("Erreur inattendue");
    expect(c.key.startsWith("raw:")).toBe(true);
    expect(c.cause.length).toBeLessThanOrEqual(80);
    expect(c.cause).not.toContain("/Users");
    expect(c.cause.endsWith("…")).toBe(true);
    expect(c.cause).not.toMatch(/mo…$/);
  });

  it("repli : message vide ou null", () => {
    expect(classify(null).rule).toBe("generic");
    expect(classify("").key).toBe("raw:");
  });

  it("est mémoïsé (même objet)", () => {
    expect(classify("x inconnu 1")).toBe(classify("x inconnu 1"));
  });
});

describe("normalize", () => {
  it("retire chemins (avec espaces), fichiers, nombres, URLs, guillemets, hex", () => {
    expect(normalize("Échec lecture /Users/Jawad/ULB - BA2/Cours12.pdf")).toBe("échec lecture #");
    expect(normalize("lecture de Cours3 (6).pdf impossible")).toBe("lecture de # impossible");
    expect(normalize("os error 61 après 120 s")).toBe("os error # après # s");
    expect(normalize("GET " + "https" + "://api.example.invalid/v1/x échoué")).toBe("get # échoué");
    expect(normalize("tag « machine learning » refusé")).toBe("tag # refusé");
    expect(normalize("hash deadbeef0123 erreur")).toBe("hash # erreur");
    expect(normalize("C:\\Users\\a\\b.pdf: boom")).toBe("#: boom");
  });
  it("max 120 caractères", () => {
    expect(normalize("zz ".repeat(200)).length).toBeLessThanOrEqual(120);
  });
  it("deux messages ne différant que par le chemin → même signature", () => {
    const a = classify("échec inconnu sur /Users/a/Cours1.pdf : boum");
    const b = classify("échec inconnu sur /Users/b/Autre dossier/Cours2.pdf : boum");
    expect(a.rule).toBe("generic");
    expect(a.key).toBe(b.key);
  });
  it("messages réellement différents → signatures différentes", () => {
    expect(classify("bug alpha").key).not.toBe(classify("bug bêta").key);
  });
});

describe("shortPath", () => {
  const job = (name: string, vault: string | null) =>
    ({ id: "j", vault, source: { name, path: `/a/${name}` } }) as unknown as Job;
  it("« fichier · coffre »", () => {
    expect(shortPath(job("Cours12.pdf", "etude"))).toBe("Cours12.pdf · etude");
    expect(shortPath(job("Cours12.pdf", null))).toBe("Cours12.pdf");
  });
});
