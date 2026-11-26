import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { Logo, logoRuns } from "./Logo";
import { logoGrid } from "./diamond";

describe("<Logo> ASCII", () => {
  it("même API : taille en px, titre accessible, plus aucune image vectorielle", () => {
    const html = renderToStaticMarkup(<Logo size={22} title="VK" />);
    expect(html).toContain('width="22"');
    expect(html).toContain('height="22"');
    expect(html).toContain('aria-label="VK"');
    expect(html).toContain("<text");
    expect(html).not.toContain("<path");
    expect(html).toContain("logo-hand"); // variante minuscule
  });

  it("mono : currentColor, sans reflet", () => {
    const html = renderToStaticMarkup(<Logo size={40} mono />);
    expect(html).toContain("logo-mono");
    expect(html).not.toContain("logo-glint");
  });

  it("couleur : reflet masqué par les glyphes", () => {
    const html = renderToStaticMarkup(<Logo size={84} />);
    expect(html).toContain("logo-glint");
    expect(html).toMatch(/<mask/);
  });

  it("chaque glyphe a sa case (x / y par caractère)", () => {
    for (const size of [22, 40, 84, 240]) {
      const grid = logoGrid(size);
      const runs = logoRuns(grid);
      const ink = grid.cells.flat().filter((c) => c.ch !== " ").length;
      expect(runs.reduce((n, r) => n + [...r.text].length, 0)).toBe(ink);
      for (const r of runs) {
        expect(r.x).toHaveLength([...r.text].length);
        expect(r.y).toHaveLength([...r.text].length);
      }
    }
  });
});
