// @vitest-environment jsdom
import { act } from "react";
import { createRoot } from "react-dom/client";
import { describe, expect, it, vi } from "vitest";
import { Tour } from "./Tour";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

function mockRect(el: HTMLElement, rect: { left: number; top: number; width: number; height: number }) {
  el.getBoundingClientRect = () => ({
    x: rect.left,
    y: rect.top,
    left: rect.left,
    top: rect.top,
    width: rect.width,
    height: rect.height,
    right: rect.left + rect.width,
    bottom: rect.top + rect.height,
    toJSON: () => ({}),
  });
}

describe("Tour spotlight fluidity", () => {
  it("garde le projecteur monté et active .is-morphing entre deux étapes sans clignotement", async () => {
    const page = document.createElement("div");
    page.setAttribute("data-screen-ready", "home");
    const nav = document.createElement("div");
    nav.setAttribute("data-tour", "nav");
    mockRect(nav, { left: 10, top: 60, width: 200, height: 420 });
    const stats = document.createElement("div");
    stats.setAttribute("data-tour", "home-stats");
    mockRect(stats, { left: 260, top: 140, width: 220, height: 180 });
    page.append(nav, stats);
    document.body.append(page);

    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);
    const go = vi.fn();

    try {
      await act(async () => {
        root.render(<Tour index={0} onPrev={vi.fn()} onNext={vi.fn()} onSkip={vi.fn()} go={go} />);
      });
      await act(async () => {
        await new Promise((r) => setTimeout(r, 40));
      });

      const tourEl = host.querySelector(".tour")!;
      const spot0 = host.querySelector<HTMLElement>(".tour-spot")!;
      expect(tourEl.classList.contains("is-shown")).toBe(true);
      expect(spot0).not.toBeNull();
      const firstWidth = spot0.style.width;

      // Passage à l'étape suivante : même nœud .tour-spot (pas de démontage), toujours .is-shown, .is-morphing actif
      await act(async () => {
        root.render(<Tour index={1} onPrev={vi.fn()} onNext={vi.fn()} onSkip={vi.fn()} go={go} />);
      });
      expect(tourEl.classList.contains("is-shown")).toBe(true);

      await act(async () => {
        await new Promise((r) => setTimeout(r, 40));
      });

      const spot1 = host.querySelector<HTMLElement>(".tour-spot")!;
      expect(spot1).toBe(spot0);
      expect(tourEl.classList.contains("is-shown")).toBe(true);
      expect(tourEl.classList.contains("is-morphing")).toBe(true);
      expect(spot1.style.width).not.toBe(firstWidth);
    } finally {
      act(() => root.unmount());
      host.remove();
      page.remove();
    }
  });
});
