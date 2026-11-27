import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { Icon, ICONS, type IconName } from "./Icon";
import { PAGES } from "../nav";

describe("<Icon> SVG inline", () => {
  it("chaque écran du menu a une icône dessinée", () => {
    for (const p of PAGES) expect(ICONS[p.icon], p.id).toBeDefined();
  });

  it("tracés valides : uniquement des commandes de chemin SVG, sur la grille 20 × 20", () => {
    for (const [name, def] of Object.entries(ICONS)) {
      for (const d of [def.d, "fill" in def ? def.fill : undefined]) {
        if (d === undefined) continue;
        expect(d, name).toMatch(/^[MmLlHhVvCcSsQqTtAaZz0-9.,\s-]+$/);
        const nums = (d.match(/-?\d*\.?\d+/g) ?? []).map(Number);
        expect(Math.max(...nums.map(Math.abs)), name).toBeLessThanOrEqual(20);
      }
    }
  });

  it("décorative, au trait, avec un calque de remplissage pour l'état actif", () => {
    const html = renderToStaticMarkup(<Icon name={"vaults" as IconName} size={18} className="glyph" />);
    expect(html).toContain('aria-hidden="true"');
    expect(html).toContain('width="18"');
    expect(html).toContain('viewBox="0 0 20 20"');
    expect(html).toContain('class="ico glyph"');
    expect(html).toContain("ico-fill");
    expect(html).not.toMatch(/https?:/);
  });
});
