import { describe, expect, it } from "vitest";
import yaml from "../../../../presets/questionnaire.yaml?raw";
import { MOCK_QUESTIONNAIRE } from "./mock-questionnaire";

/** Lecture minimale du YAML (id / question / help / kind), suffisante pour comparer. */
function field(block: string, key: string): string | undefined {
  const m = block.match(new RegExp(`^\\s*${key}:\\s*"?(.*?)"?\\s*$`, "m"));
  return m?.[1];
}

describe("backend simulé : questionnaire réel", () => {
  const blocks = yaml.split(/^- id: /m).slice(1);

  it("même questions, même ordre, mêmes libellés et aides", () => {
    expect(MOCK_QUESTIONNAIRE.map((q) => q.id)).toEqual(blocks.map((b) => b.split("\n")[0].trim()));
    blocks.forEach((b, i) => {
      const q = MOCK_QUESTIONNAIRE[i];
      expect(q.question).toBe(field(b, "question"));
      expect(q.kind).toBe(field(b, "kind"));
      expect(q.help ?? undefined).toBe(field(b, "help"));
    });
  });
});
