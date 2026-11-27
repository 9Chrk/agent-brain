import { describe, expect, it } from "vitest";
import type { Question } from "../../ipc/api";
import { estimateTotal, groupBySection, nextSteps, sectionOf, initialDraft, isEmpty, optionGlyph, progressRatio, remainingCount, shortLabel, shortOption, splitQuestion, summaryLines, toggleOption } from "./view";
import { MOCK_QUESTIONNAIRE } from "../../ipc/mock-questionnaire";

const q = (id: string, kind: Question["kind"], extra: Partial<Question> = {}): Question => ({ id, question: `${id} ?`, kind, options: [], next: {}, ...extra });

const QS: Question[] = [
  q("vault_path", "path", { default: "~/Obsidian" }),
  q("usage", "multi", { options: [{ id: "cours", label: "Cours / études" }, { id: "dev", label: "Mémoire technique de dev" }] }),
  q("llm_mode", "single", {
    options: [
      { id: "local", label: "100 % local (Ollama…) — rien ne sort" },
      { id: "api", label: "Clé API (Anthropic, OpenAI…)" },
    ],
    default: "local",
  }),
  q("api_provider", "single", { only_if: "llm_mode=api", options: [{ id: "openai", label: "OpenAI" }] }),
  q("custom_needs", "text"),
];

describe("optionGlyph", () => {
  it("mappe par id puis par mots-clés (accents ignorés)", () => {
    expect(optionGlyph("cours", "Cours / études")).toBe("∑");
    expect(optionGlyph("x", "Étudiant")).toBe("∑");
    expect(optionGlyph("dev")).toBe("</>");
    expect(optionGlyph("recherche")).toBe("◎");
    expect(optionGlyph("perso")).toBe("◇");
    expect(optionGlyph("pro")).toBe("▣");
    expect(optionGlyph("lecture")).toBe("≡");
    expect(optionGlyph("journal")).toBe("✎");
    expect(optionGlyph("recettes")).toBe("◌");
    expect(optionGlyph("local")).toBe("⌂");
    expect(optionGlyph("api", "Clé API")).toBe("⇅");
    expect(optionGlyph("none")).toBe("∅");
    expect(optionGlyph("zzz", "Quelque chose")).toBe("◆");
  });
});

describe("libellés", () => {
  it("raccourcit question et option", () => {
    expect(shortLabel(QS[2])).toBe("Moteur IA");
    expect(shortLabel({ id: "x", question: "Une question très très longue pour rien ?" })).toMatch(/…$/);
    expect(shortOption("100 % local (Ollama…) — rien ne sort")).toBe("100 % local");
    expect(shortOption("PARA (Projets…)")).toBe("PARA");
  });
});

describe("brouillon", () => {
  it("défauts et bascule", () => {
    expect(initialDraft(QS[2])).toEqual(["local"]);
    expect(initialDraft(QS[0])).toBe("~/Obsidian");
    expect(initialDraft(QS[1], ["dev"])).toEqual(["dev"]);
    expect(toggleOption(QS[1], ["cours"], "dev")).toEqual(["cours", "dev"]);
    expect(toggleOption(QS[1], ["cours", "dev"], "cours")).toEqual(["dev"]);
    expect(toggleOption(QS[2], ["local"], "api")).toEqual(["api"]);
    expect(isEmpty(" ")).toBe(true);
    expect(isEmpty([])).toBe(true);
    expect(isEmpty(["a"])).toBe(false);
  });
});

describe("progression", () => {
  it("suit le branchement (défaut local → pas de fournisseur)", () => {
    expect(remainingCount(QS, QS[0], {})).toBe(4);
    expect(remainingCount(QS, QS[0], { llm_mode: ["api"] })).toBe(5);
    expect(estimateTotal(QS, 2, QS[2], {})).toBe(4);
    expect(estimateTotal(QS, 0, null, {})).toBe(1);
    expect(progressRatio(2, 4)).toBe(0.5);
    expect(progressRatio(9, 4)).toBe(1);
    expect(progressRatio(1, 0)).toBe(0);
  });
});

describe("summaryLines", () => {
  it("liste les réponses non vides dans l'ordre, avec les libellés", () => {
    const lines = summaryLines(QS, { vault_path: "~/V", usage: ["cours", "dev"], llm_mode: ["local"], custom_needs: "" }, ["vault_path", "usage", "llm_mode", "custom_needs", "usage"]);
    expect(lines).toEqual([
      { id: "vault_path", key: "Coffre", value: "~/V" },
      { id: "usage", key: "Usage", value: "Cours / études, Mémoire technique de dev" },
      { id: "llm_mode", key: "Moteur IA", value: "100 % local" },
    ]);
  });
});

describe("splitQuestion : les indications restent un sous-titre", () => {
  it("parenthèses → notes, titre sans parenthèses", () => {
    expect(splitQuestion({ question: "Un dossier à surveiller ? (laisser vide pour aucun)" })).toEqual({
      title: "Un dossier à surveiller ?",
      notes: ["Laisser vide pour aucun"],
    });
    expect(splitQuestion({ question: "Budget mensuel maximum pour les IA cloud (USD, 0 = pas de limite) ?" })).toEqual({
      title: "Budget mensuel maximum pour les IA cloud ?",
      notes: ["USD, 0 = pas de limite"],
    });
  });

  it("`help` s'ajoute aux notes, sans point final", () => {
    const t = splitQuestion({ question: "Un besoin ? (texte libre, facultatif)", help: "Génère CUSTOM_NEEDS.md." });
    expect(t.notes).toEqual(["Texte libre, facultatif", "Génère CUSTOM_NEEDS.md"]);
  });

  it("toutes les vraies questions : titre court, aucune parenthèse, aides conservées", () => {
    for (const q of MOCK_QUESTIONNAIRE) {
      const t = splitQuestion(q);
      expect(t.title).not.toMatch(/[()]/);
      expect(t.title.length).toBeLessThanOrEqual(60);
      if (q.help) expect(t.notes.join(" ")).toContain(q.help.replace(/\.$/, "").slice(1));
      if (/\(/.test(q.question)) expect(t.notes.length).toBeGreaterThan(0);
    }
    const kinds = new Set(MOCK_QUESTIONNAIRE.filter((q) => splitQuestion(q).notes.length).map((q) => q.kind));
    for (const k of ["single", "text", "path", "number"]) expect(kinds).toContain(k);
  });
});

describe("onboarding — visite de l'app", () => {
  it("chaque réponse est rangée dans la section où on la retrouve", () => {
    const lines = [
      { id: "vault_path", key: "Coffre", value: "~/Obsidian" },
      { id: "llm_mode", key: "Moteur IA", value: "Clé API" },
      { id: "language", key: "Langue", value: "fr" },
      { id: "inconnue", key: "?", value: "x" },
    ];
    const g = groupBySection(lines);
    expect(g.map((x) => x.section)).toEqual(["vaults", "models", "watch", "settings"]);
    expect(g[0].lines.map((l) => l.id)).toEqual(["vault_path"]);
    expect(g[2].lines).toEqual([]);
    expect(g[3].lines.map((l) => l.id)).toEqual(["language", "inconnue"]);
    expect(sectionOf("budget")).toBe("models");
  });

  it("premiers pas : clé API si besoin, dossier à suivre s'il n'y en a pas, trois au plus", () => {
    expect(nextSteps({}).map((s) => s.go)).toEqual(["drop", "watch", "vaults"]);
    expect(nextSteps({ llm_mode: ["api"], watch_dir: "~/Downloads" }).map((s) => s.go)).toEqual(["drop", "models", "vaults"]);
    expect(nextSteps({ llm_mode: ["api"] }).map((s) => s.go)).toEqual(["drop", "models", "watch"]);
  });
});
