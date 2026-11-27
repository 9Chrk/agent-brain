// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from "vitest";
import { useState } from "react";
import { Badge, Pill } from "./Badge";
import { Button, IconButton } from "./Button";
import { Card } from "./Card";
import { Checkbox } from "./Checkbox";
import { SettingRow } from "./SettingRow";
import { Switch } from "./Switch";
import { Tabs, tabPanelProps } from "./Tabs";
import { cleanup, click, fire, key, q, render } from "./testing";

afterEach(cleanup);

describe("Button / IconButton", () => {
  it("variante principale = accent, type button par défaut", () => {
    render(<Button variant="primary">Enregistrer</Button>);
    const b = q<HTMLButtonElement>("button");
    expect(b.className).toBe("btn btn-primary");
    expect(b.type).toBe("button");
  });

  it("le bouton icône a un nom accessible et une info-bulle au focus (pas de title natif)", () => {
    render(<IconButton label="Annuler le job" icon={<span>×</span>} shortcut="⌫" />);
    const b = q<HTMLButtonElement>("button");
    expect(b.getAttribute("aria-label")).toBe("Annuler le job");
    expect(b.hasAttribute("title")).toBe(false);
    fire(b, "focusin");
    const tip = q('[role="tooltip"]');
    expect(tip.textContent).toContain("Annuler le job");
    expect(tip.textContent).toContain("⌫");
    expect(b.getAttribute("aria-describedby")).toBe(tip.id);
    fire(b, "focusout");
    expect(document.querySelector('[role="tooltip"]')).toBeNull();
  });
});

describe("Card", () => {
  it("surface niveau 2, jamais repliable (aucun bouton dans l'en-tête sans actions)", () => {
    render(
      <Card title="Fournisseurs" sub="3 actifs">
        corps
      </Card>,
    );
    const c = q("section");
    expect(c.className).toContain("surface-2");
    expect(c.querySelector("header button")).toBeNull();
    expect(c.textContent).toContain("corps");
  });
});

describe("Switch", () => {
  it("role=switch, aria-checked, bascule au clic et à Entrée (une seule fois)", () => {
    const onChange = vi.fn();
    render(<Switch checked={false} onChange={onChange} label="Fond ASCII" />);
    const s = q('[role="switch"]');
    expect(s.getAttribute("aria-checked")).toBe("false");
    click(s);
    expect(onChange).toHaveBeenLastCalledWith(true);
    key(s, "Enter");
    expect(onChange).toHaveBeenCalledTimes(2);
  });
});

describe("Checkbox", () => {
  it("case native restylée, libellé cliquable, état mixte", () => {
    function Box() {
      const [v, setV] = useState(false);
      return <Checkbox checked={v} onChange={setV} label="par défaut" />;
    }
    render(<Box />);
    const input = q<HTMLInputElement>("input");
    expect(input.className).toBe("ui-check");
    click(q("label span"));
    expect(input.checked).toBe(true);
    cleanup();
    render(<Checkbox checked={false} onChange={() => {}} indeterminate aria-label="tout" />);
    expect(q<HTMLInputElement>("input").indeterminate).toBe(true);
    expect(q("input").getAttribute("aria-checked")).toBe("mixed");
  });
});

describe("Badge / Pill", () => {
  it("rien à 0, plafond à 999+", () => {
    const { host, rerender } = render(<Badge count={0} />);
    expect(host.innerHTML).toBe("");
    rerender(<Badge count={1200} label="à réviser" />);
    expect(host.textContent).toBe("999+");
    expect(q(".ui-badge").getAttribute("aria-label")).toBe("1200 à réviser");
  });

  it("une pastille porte toujours un libellé (pas la couleur seule)", () => {
    render(<Pill tone="danger">Erreur</Pill>);
    expect(q(".ui-pill").textContent).toBe("Erreur");
    expect(q(".ui-pill").className).toContain("tone-danger");
  });
});

describe("Tabs", () => {
  const ITEMS = [
    { id: "queue", label: "En cours & File", count: 3 },
    { id: "failed", label: "Échecs", count: 0 },
    { id: "history", label: "Historique" },
  ] as const;

  function Host() {
    const [v, setV] = useState<(typeof ITEMS)[number]["id"]>("queue");
    return (
      <>
        <Tabs items={ITEMS} value={v} onChange={setV} label="Activité" idBase="act" />
        <div {...tabPanelProps("act", v)}>{v}</div>
      </>
    );
  }

  it("tablist accessible, focus itinérant, flèches et Début / Fin", () => {
    render(<Host />);
    expect(q('[role="tablist"]').getAttribute("aria-label")).toBe("Activité");
    const tabs = Array.from(document.querySelectorAll('[role="tab"]'));
    expect(tabs.map((t) => t.getAttribute("tabindex"))).toEqual(["0", "-1", "-1"]);
    expect(tabs[0].getAttribute("aria-controls")).toBe("act-panel-queue");
    expect(tabs[0].textContent).toBe("En cours & File3");
    expect(tabs[1].textContent).toBe("Échecs"); // compteur masqué à 0
    key(tabs[0], "ArrowRight");
    expect(tabs[1].getAttribute("aria-selected")).toBe("true");
    expect(document.activeElement).toBe(tabs[1]);
    key(tabs[1], "End");
    expect(q('[role="tabpanel"]').textContent).toBe("history");
    key(tabs[2], "ArrowRight");
    expect(tabs[0].getAttribute("aria-selected")).toBe("true");
  });
});

describe("SettingRow", () => {
  it("libellé relié au contrôle, description à gauche", () => {
    render(
      <SettingRow label="Fond ASCII" description="Animation discrète derrière le contenu." htmlFor="ascii">
        <Switch id="ascii" checked onChange={() => {}} />
      </SettingRow>,
    );
    expect(q("label").getAttribute("for")).toBe("ascii");
    expect(q(".ui-setting-desc").textContent).toContain("Animation");
  });
});
