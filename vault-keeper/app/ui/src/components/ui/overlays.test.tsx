// @vitest-environment jsdom
import { afterEach, describe, expect, it, vi } from "vitest";
import { useState } from "react";
import { InspectorDrawer } from "./InspectorDrawer";
import { Modal } from "./Modal";
import { Select, nextEnabled, typeahead, type SelectOption } from "./Select";
import { cleanup, click, key, pointerDown, q, render } from "./testing";

afterEach(cleanup);

type V = "etude" | "perso" | "dev" | "docs";
const OPTS: SelectOption<V>[] = [
  { value: "etude", label: "etude" },
  { value: "perso", label: "perso", disabled: true },
  { value: "dev", label: "dev" },
  { value: "docs", label: "docs" },
];

describe("Select — logique pure", () => {
  it("saute les options désactivées et boucle", () => {
    expect(nextEnabled(OPTS, 0, 1)).toBe(2);
    expect(nextEnabled(OPTS, 2, -1)).toBe(0);
    expect(nextEnabled(OPTS, 3, 1)).toBe(0);
    expect(nextEnabled([{ disabled: true }], 0, 1)).toBe(-1);
  });
  it("saisie d'une lettre : option suivante qui commence par elle", () => {
    expect(typeahead(OPTS, 2, "d")).toBe(3);
    expect(typeahead(OPTS, 3, "D")).toBe(2);
    expect(typeahead(OPTS, 0, "p")).toBe(-1); // perso est désactivé
  });
});

describe("Select — clavier et ARIA", () => {
  function Host({ onChange }: { onChange?: (v: V) => void }) {
    const [v, setV] = useState<V | null>("etude");
    return (
      <Select<V>
        value={v}
        options={OPTS}
        label="Coffre cible"
        onChange={(n) => {
          setV(n);
          onChange?.(n);
        }}
      />
    );
  }

  it("↓ ouvre sur l'option courante, ↓ saute la désactivée, Entrée choisit et rend le focus", () => {
    const onChange = vi.fn();
    render(<Host onChange={onChange} />);
    const btn = q<HTMLButtonElement>('button[aria-haspopup="listbox"]');
    expect(btn.textContent).toContain("etude");
    btn.focus();
    key(btn, "ArrowDown");
    expect(btn.getAttribute("aria-expanded")).toBe("true");
    const list = q('[role="listbox"]');
    expect(btn.getAttribute("aria-controls")).toBe(list.id);
    expect(document.activeElement).toBe(list);
    const active = () => document.getElementById(list.getAttribute("aria-activedescendant") ?? "")?.textContent;
    expect(active()).toContain("etude");
    key(list, "ArrowDown");
    expect(active()).toContain("dev");
    key(list, "Enter");
    expect(onChange).toHaveBeenCalledWith("dev");
    expect(document.querySelector('[role="listbox"]')).toBeNull();
    expect(document.activeElement).toBe(btn);
    expect(btn.textContent).toContain("dev");
  });

  it("Échap ferme sans choisir ; clic hors ferme ; option désactivée non choisissable", () => {
    const onChange = vi.fn();
    render(<Host onChange={onChange} />);
    const btn = q('button[aria-haspopup="listbox"]');
    click(btn);
    const opts = document.querySelectorAll('[role="option"]');
    expect(opts[1].getAttribute("aria-disabled")).toBe("true");
    expect(opts[0].getAttribute("aria-selected")).toBe("true");
    click(opts[1]);
    expect(onChange).not.toHaveBeenCalled();
    key(q('[role="listbox"]'), "Escape");
    expect(document.querySelector('[role="listbox"]')).toBeNull();
    click(btn);
    pointerDown(document.body);
    expect(document.querySelector('[role="listbox"]')).toBeNull();
  });
});

describe("Modal", () => {
  function Host({ onClose }: { onClose: () => void }) {
    return (
      <Modal open onClose={onClose} title="Ajouter un fournisseur" description="Trois étapes." footer={<button type="button">Suivant</button>}>
        <input aria-label="Nom" />
      </Modal>
    );
  }

  it("dialog modal nommé, focus dedans, piège Tab, Échap ferme", () => {
    const onClose = vi.fn();
    render(<Host onClose={onClose} />);
    const d = q('[role="dialog"]');
    expect(d.getAttribute("aria-modal")).toBe("true");
    expect(document.getElementById(d.getAttribute("aria-labelledby")!)?.textContent).toBe("Ajouter un fournisseur");
    expect(document.getElementById(d.getAttribute("aria-describedby")!)?.textContent).toBe("Trois étapes.");
    expect(d.contains(document.activeElement)).toBe(true);
    const last = q("footer button", d);
    last.focus();
    key(last, "Tab");
    expect(document.activeElement).toBe(q('button[aria-label="Fermer"]', d));
    key(document.activeElement!, "Escape");
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("clic sur le voile ferme, clic dans la modale non ; focus rendu à l'ouvreur", () => {
    function Opener() {
      const [open, setOpen] = useState(false);
      return (
        <>
          <button type="button" id="opener" onClick={() => setOpen(true)}>
            ouvrir
          </button>
          <Modal open={open} onClose={() => setOpen(false)} title="T">
            x
          </Modal>
        </>
      );
    }
    render(<Opener />);
    const opener = q<HTMLButtonElement>("#opener");
    opener.focus();
    click(opener);
    pointerDown(q('[role="dialog"]'));
    expect(document.querySelector('[role="dialog"]')).not.toBeNull();
    pointerDown(q(".ui-scrim"));
    expect(document.querySelector('[role="dialog"]')).toBeNull();
    expect(document.activeElement).toBe(opener);
  });
});

describe("InspectorDrawer", () => {
  it("Échap et clic hors ferment ; un clic dans une liste déroulante ne ferme pas", () => {
    const onClose = vi.fn();
    render(
      <>
        <button type="button" id="dehors">
          dehors
        </button>
        <InspectorDrawer open onClose={onClose} title="rapport.pdf" sub="~/Inbox/rapport.pdf">
          <p>détail</p>
        </InspectorDrawer>
      </>,
    );
    const d = q('[role="dialog"]');
    expect(d.getAttribute("aria-modal")).toBe("false");
    expect(d.contains(document.activeElement)).toBe(true);
    const fakeList = document.createElement("ul");
    fakeList.className = "ui-listbox";
    document.body.appendChild(fakeList);
    pointerDown(fakeList);
    expect(onClose).not.toHaveBeenCalled();
    pointerDown(q("#dehors"));
    expect(onClose).toHaveBeenCalledTimes(1);
    key(d, "Escape");
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  it("Échap ne ferme que la surface du dessus (liste ouverte dans l'inspecteur)", () => {
    const onClose = vi.fn();
    function Host() {
      const [v, setV] = useState<V | null>(null);
      return (
        <InspectorDrawer open onClose={onClose} title="job">
          <Select<V> value={v} options={OPTS} onChange={setV} label="Coffre" />
        </InspectorDrawer>
      );
    }
    render(<Host />);
    click(q('button[aria-haspopup="listbox"]'));
    key(q('[role="listbox"]'), "Escape");
    expect(document.querySelector('[role="listbox"]')).toBeNull();
    expect(onClose).not.toHaveBeenCalled();
  });
});
