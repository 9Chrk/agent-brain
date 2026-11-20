import { describe, expect, it } from "vitest";
import type { Question } from "../../ipc/api";
import { nextQuestion } from "./flow";

const q = (id: string, extra: Partial<Question> = {}): Question => ({ id, question: id, kind: "single", options: [{ id: "a", label: "a" }, { id: "b", label: "b" }], next: {}, ...extra });

describe("branchements du QCM", () => {
  const qs = [q("mode", { next: { b: "api" } }), q("local", { only_if: "mode=a" }), q("api", { only_if: "mode=b" }), q("fin", { kind: "text", options: [] })];

  it("suit l'ordre et saute les only_if non satisfaits", () => {
    expect(nextQuestion(qs, null, {})?.id).toBe("mode");
    expect(nextQuestion(qs, "mode", { mode: ["a"] })?.id).toBe("local");
    expect(nextQuestion(qs, "local", { mode: ["a"] })?.id).toBe("fin");
  });

  it("applique next", () => {
    expect(nextQuestion(qs, "mode", { mode: ["b"] })?.id).toBe("api");
    expect(nextQuestion(qs, "api", { mode: ["b"] })?.id).toBe("fin");
    expect(nextQuestion(qs, "fin", {})).toBeNull();
  });
});
