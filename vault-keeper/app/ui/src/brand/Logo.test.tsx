import { describe, expect, it } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { Logo } from "./Logo";

describe("<Logo> Synapse", () => {
  it("rend l'emblème vectoriel avec taille en px et titre accessible", () => {
    const html = renderToStaticMarkup(<Logo size={22} title="Synapse" />);
    expect(html).toContain('width="22"');
    expect(html).toContain('height="22"');
    expect(html).toContain('aria-label="Synapse"');
    expect(html).toContain("logo-synapse");
    expect(html).toContain("<path");
    expect(html).not.toContain("<text");
  });

  it("titre par défaut : Synapse", () => {
    const html = renderToStaticMarkup(<Logo />);
    expect(html).toContain('aria-label="Synapse"');
  });

  it("mono : currentColor, sans reflet ni dégradé", () => {
    const html = renderToStaticMarkup(<Logo size={40} mono />);
    expect(html).toContain("logo-mono");
    expect(html).not.toContain("logo-glint");
    expect(html).not.toContain("<mask");
  });

  it("couleur : cœur dégradé et reflet masqué", () => {
    const html = renderToStaticMarkup(<Logo size={72} />);
    expect(html).toContain("logo-glint");
    expect(html).toMatch(/<mask/);
    expect(html).toContain("logo-core");
  });
});
