import { describe, expect, it } from "vitest";
import { describeDecision, describeWhen } from "./model";

describe("aiguillage", () => {
  it("décrit chaque décision", () => {
    expect(describeDecision({ decision: "route", vault: "ulb", folder: "Cours", note_type: null, rule: "^cours" }).title).toBe("ulb / Cours");
    expect(describeDecision({ decision: "inbox", vault: "perso", reason: "?" }).tone).toBe("warn");
    expect(describeDecision({ decision: "needs_llm", vault: "perso" }).detail).toMatch(/modèle/);
  });
  it("résume les conditions d'une route", () => {
    expect(describeWhen({})).toBe("tout");
    expect(describeWhen({ kind: ["cours", "article"], lang: "fr", has_code: true })).toBe("cours | article · fr · code");
  });
});
