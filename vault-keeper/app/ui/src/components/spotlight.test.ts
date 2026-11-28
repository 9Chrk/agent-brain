import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { installSpotlight } from "./spotlight";

const el = (tag: string, cls?: string, id?: string, parent: HTMLElement = document.body) => {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (id) e.id = id;
  parent.appendChild(e);
  return e;
};
const move = (target: Element) => target.dispatchEvent(new MouseEvent("pointermove", { bubbles: true, clientX: 40, clientY: 12 }));

describe("lueur au pointeur", () => {
  let stop = () => {};
  beforeEach(() => {
    // rAF synchrone : la lueur est coalescée à la frame, le test vérifie le résultat posé.
    vi.stubGlobal("requestAnimationFrame", (cb: FrameRequestCallback) => {
      cb(0);
      return 0;
    });
  });
  afterEach(() => {
    vi.unstubAllGlobals();
    stop();
    document.body.replaceChildren();
  });

  it("pose la position du pointeur sur la surface survolée, pas ailleurs", () => {
    const panel = el("section", "panel");
    const inside = el("button", undefined, "in", panel);
    const outside = el("p", undefined, "out");
    stop = installSpotlight();
    move(inside);
    expect(panel.style.getPropertyValue("--mx")).toBe("40px");
    expect(panel.style.getPropertyValue("--my")).toBe("12px");
    move(outside);
    expect(outside.style.getPropertyValue("--mx")).toBe("");
  });

  it("se désinstalle proprement", () => {
    const card = el("div", "card");
    installSpotlight()();
    move(card);
    expect(card.style.getPropertyValue("--mx")).toBe("");
  });
});
