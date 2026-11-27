import { describe, expect, it } from "vitest";
import type { SearchHit } from "../../ipc/api";
import { filterHits, fold, highlight, parseSnippet, pushRecent, queryTerms, relevance, splitPath, stepIndex, toggleVault, vaultCounts, vaultOptions } from "./logic";
import { downsample, glyphFor, inkOf, mix, parseHex, quantize, RAMP, toGlyphRows } from "./glyphs";
import { buildScene, HORIZON, parallax, twinkle } from "./scene";
import { mockSearch } from "../../ipc/mockSearch";

const hit = (vault: string, path: string, score = 1): SearchHit => ({ vault, path, title: path, snippet: "", score });
const text = (s: { text: string }[]) => s.map((x) => x.text).join("");

describe("extraits et surlignage", () => {
  it("découpe les marqueurs du moteur en segments", () => {
    const s = parseSnippet("...un >>> sous-groupe <<< est >>> distingué <<<.");
    expect(s).toEqual([
      { text: "...un ", hit: false },
      { text: "sous-groupe", hit: true },
      { text: " est ", hit: false },
      { text: "distingué", hit: true },
      { text: ".", hit: false },
    ]);
  });
  it("reste du texte : balises HTML et marqueurs orphelins non interprétés", () => {
    const s = parseSnippet("<img src=x onerror=1> >>> a <<< puis >>> b");
    expect(s[0]).toEqual({ text: "<img src=x onerror=1> ", hit: false });
    expect(s[1]).toEqual({ text: "a", hit: true });
    expect(text(s)).toBe("<img src=x onerror=1> a puis >>> b");
    expect(parseSnippet("")).toEqual([]);
  });
  it("replie accents et casse sans décaler les index", () => {
    expect(fold("Théorie ÉTÉ")).toBe("theorie ete");
    expect(fold("Straße").length).toBe("Straße".length);
  });
  it("surligne par préfixe de mot, sans accents", () => {
    const s = highlight("Théorie des groupes", queryTerms("theo GROUP"));
    expect(s.filter((x) => x.hit).map((x) => x.text)).toEqual(["Théo", "group"]);
    expect(text(s)).toBe("Théorie des groupes");
    // pas au milieu d'un mot
    expect(highlight("sous-groupe", ["roupe"]).some((x) => x.hit)).toBe(false);
    expect(highlight("abc", [])).toEqual([{ text: "abc", hit: false }]);
  });
  it("termes de requête : ≥ 2 caractères, nettoyés, uniques", () => {
    expect(queryTerms("  a RSA rsa (clé)  x\" ")).toEqual(["rsa", "cle"]);
  });
});

describe("filtres par coffre", () => {
  const hits = [hit("main", "a", 3), hit("ulb", "b", 2), hit("main", "c", 1)];
  it("compte, propose et filtre", () => {
    expect(vaultCounts(hits)).toEqual([["main", 2], ["ulb", 1]]);
    expect(vaultOptions(["main", "perso"], hits)).toEqual(["main", "perso", "ulb"]);
    expect(filterHits(hits, new Set())).toHaveLength(3);
    expect(filterHits(hits, new Set(["ulb"])).map((h) => h.path)).toEqual(["b"]);
    const s = toggleVault(new Set(["main"]), "ulb");
    expect([...s].sort()).toEqual(["main", "ulb"]);
    expect([...toggleVault(s, "main")]).toEqual(["ulb"]);
  });
  it("chemins, requêtes récentes, pertinence", () => {
    expect(splitPath("01-Cours/Algèbre/Groupes.md")).toEqual({ folder: "01-Cours/Algèbre", name: "Groupes" });
    expect(splitPath("Note")).toEqual({ folder: "", name: "Note" });
    expect(pushRecent(["RSA", "b"], "rsa ")).toEqual(["rsa", "b"]);
    expect(pushRecent(["a"], "  ")).toEqual(["a"]);
    expect(pushRecent(["1", "2", "3"], "4", 3)).toEqual(["4", "1", "2"]);
    expect(relevance(5, 10)).toBe(0.5);
    expect(relevance(5, 0)).toBe(0);
  });
});

describe("conversion image → glyphes", () => {
  it("rampe bornée, du vide au plein", () => {
    expect(glyphFor(0)).toBe(" ");
    expect(glyphFor(1)).toBe(RAMP[RAMP.length - 1]);
    expect(glyphFor(-3)).toBe(" ");
    expect(glyphFor(9)).toBe("@");
    expect(quantize(0.999, 4)).toBe(3);
    expect(quantize(-1, 4)).toBe(0);
  });
  it("réduit une image par moyenne de boîtes", () => {
    // 4×2 : moitié gauche noire, moitié droite blanche → 2×1
    const img = [0, 0, 1, 1, 0, 0, 1, 1];
    expect([...downsample(img, 4, 2, 2, 1)]).toEqual([0, 1]);
    expect(toGlyphRows(downsample(img, 4, 2, 2, 1), 2, 1)).toEqual([" @"]);
    // sur papier clair, l'ombre est tracée
    expect(toGlyphRows([0, 1], 2, 1, false)).toEqual(["@ "]);
    expect(inkOf(0.2, true)).toBeCloseTo(0.2);
  });
  it("couleurs", () => {
    expect(parseHex("#fff")).toEqual([255, 255, 255]);
    expect(parseHex("#0a0910cc")).toEqual([10, 9, 16]);
    expect(parseHex("nope")).toEqual([128, 128, 128]);
    expect(mix([0, 0, 0], [255, 255, 255], 0.5)).toBe("rgb(128,128,128)");
  });
});

describe("scène gravée", () => {
  const g = { width: 600, height: 360, cellW: 6, cellH: 11, margin: 2 };
  const s = buildScene(g);
  it("dimensions, déterminisme et valeurs bornées", () => {
    expect(s.cols).toBe(100 + 4);
    expect(s.rows).toBe(Math.ceil(360 / 11));
    expect(s.sky).toHaveLength(s.cols * s.rows);
    expect(buildScene(g).sky).toEqual(s.sky);
    for (const a of [s.sky, s.far.lum, s.near.lum, s.near.alpha]) for (const v of a) expect(v >= 0 && v <= 1).toBe(true);
  });
  it("ciel au-dessus, décor en bas, étoiles seulement dans le ciel", () => {
    const top = Math.floor(s.rows * 0.1), bottom = s.rows - 1;
    const cover = (r: number) => { let n = 0; for (let c = 0; c < s.cols; c++) n += Math.max(s.far.alpha[r * s.cols + c], s.near.alpha[r * s.cols + c]); return n / s.cols; };
    expect(cover(top)).toBeLessThan(0.15); // quelques chapiteaux au plus
    expect(cover(bottom)).toBeGreaterThan(0.95);
    expect(s.stars.length).toBeGreaterThan(10);
    for (const st of s.stars) expect(st.r).toBeLessThan(Math.ceil(s.rows * (HORIZON + 0.02)));
  });
  it("scintillement et parallaxe bornés", () => {
    const st = s.stars[0];
    for (let t = 0; t < 10; t += 0.37) {
      const b = twinkle(st, t);
      expect(b).toBeGreaterThanOrEqual(st.b * 0.1 - 1e-9);
      expect(b).toBeLessThanOrEqual(st.b + 1e-9);
    }
    expect(parallax(0, 0, 1)).toEqual([-0, -0]);
    expect(parallax(5, 0, 1, 10)[0]).toBe(-10);
  });
});

describe("recherche simulée", () => {
  it("ET logique, préfixes, filtre de coffre, extrait balisé", () => {
    const r = mockSearch("sous-groupe disting", undefined, 10);
    expect(r[0].title).toBe("Théorie des groupes");
    expect(r[0].snippet).toContain(">>> distingué <<<");
    expect(mockSearch("groupe", "ulb", 10).every((h) => h.vault === "ulb")).toBe(true);
    expect(mockSearch("x", undefined, 10)).toEqual([]);
  });
});

describe("navigation clavier dans les résultats", () => {
  it("descend, plafonne au dernier et remonte vers le champ", () => {
    expect(stepIndex(-1, 1, 3)).toBe(0);
    expect(stepIndex(1, 1, 3)).toBe(2);
    expect(stepIndex(2, 1, 3)).toBe(2);
    expect(stepIndex(0, -1, 3)).toBe(-1);
  });
  it("reste sur le champ sans résultat", () => {
    expect(stepIndex(-1, 1, 0)).toBe(-1);
  });
});
