// @vitest-environment jsdom
import { act } from "react";
import { createRoot } from "react-dom/client";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { SearchHit } from "../../ipc/api";

const state = vi.hoisted(() => ({ store: {} as Record<string, unknown> }));
vi.mock("../../store", () => ({ useVk: () => state.store }));

import { Search } from "./Search";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

function setText(el: HTMLTextAreaElement, value: string) {
  Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")?.set?.call(el, value);
  el.dispatchEvent(new Event("input", { bubbles: true }));
}

function setSelect(el: HTMLSelectElement, value: string) {
  Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value")?.set?.call(el, value);
  el.dispatchEvent(new Event("change", { bubbles: true }));
}

function deferred<T>() {
  let resolve!: (v: T) => void;
  let reject!: (e: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

const hit = (vault: string, title: string, path = `${title}.md`): SearchHit => ({
  vault,
  path,
  title,
  snippet: `Extrait pour >>> ${title} <<<`,
  score: 1,
});

describe("Search (VK-59)", () => {
  beforeEach(() => {
    localStorage.clear();
  });

  it("relance searchNotes au changement de coffre et au retour sur « Tous les coffres » à requête identique", async () => {
    const searchNotes = vi.fn(async (_q: string, vault?: string) => {
      if (vault === "ULBVault") return [hit("ULBVault", "Note ULB hors top-40 global")];
      return [hit("Personal", "Note globale Personal")];
    });
    state.store = {
      status: { vaults: [["ULBVault", "/v/ulb"], ["Personal", "/v/perso"]], allowed_hosts: [] },
      toast: vi.fn(),
      b: { searchNotes, openNote: vi.fn(), reindexNotes: vi.fn() },
    };

    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);

    try {
      await act(async () => {
        root.render(<Search go={vi.fn()} ascii={false} setAscii={vi.fn()} />);
      });

      const textarea = host.querySelector<HTMLTextAreaElement>("#search-q")!;
      await act(async () => {
        setText(textarea, "algèbre");
      });
      await act(async () => {
        textarea.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }));
      });

      expect(searchNotes).toHaveBeenCalledTimes(1);
      expect(searchNotes).toHaveBeenNthCalledWith(1, "algèbre", undefined, 40);
      expect(host.textContent).toContain("Note globale Personal");

      const select = host.querySelector<HTMLSelectElement>(".vault-select select")!;
      await act(async () => {
        setSelect(select, "ULBVault");
      });

      expect(searchNotes).toHaveBeenCalledTimes(2);
      expect(searchNotes).toHaveBeenNthCalledWith(2, "algèbre", "ULBVault", 40);
      expect(host.textContent).toContain("Note ULB hors top-40 global");
      expect(host.textContent).not.toContain("Note globale Personal");

      await act(async () => {
        setSelect(select, "");
      });

      expect(searchNotes).toHaveBeenCalledTimes(3);
      expect(searchNotes).toHaveBeenNthCalledWith(3, "algèbre", undefined, 40);
      expect(host.textContent).toContain("Note globale Personal");
      expect(host.textContent).not.toContain("Note ULB hors top-40 global");
    } finally {
      act(() => root.unmount());
      host.remove();
    }
  });

  it("finalise les tours remplacés lorsque deux recherches concurrentes se résolvent dans l'ordre inverse", async () => {
    const first = deferred<SearchHit[]>();
    const second = deferred<SearchHit[]>();
    const searchNotes = vi.fn((query: string) => (query === "alpha" ? first.promise : second.promise));

    state.store = {
      status: { vaults: [["ULBVault", "/v/ulb"]], allowed_hosts: [] },
      toast: vi.fn(),
      b: { searchNotes, openNote: vi.fn(), reindexNotes: vi.fn() },
    };

    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);

    try {
      await act(async () => {
        root.render(<Search go={vi.fn()} ascii={false} setAscii={vi.fn()} />);
      });

      const textarea = () => host.querySelector<HTMLTextAreaElement>("#search-q")!;
      await act(async () => {
        setText(textarea(), "alpha");
      });
      await act(async () => {
        textarea().dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }));
      });
      expect(host.querySelectorAll(".thinking").length).toBe(1);

      await act(async () => {
        setText(textarea(), "beta");
      });
      await act(async () => {
        textarea().dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true }));
      });

      // La 2e recherche se résout en premier, puis la 1re (obsolète) se résout ensuite.
      await act(async () => {
        second.resolve([hit("ULBVault", "Résultat Beta")]);
      });
      await act(async () => {
        first.resolve([hit("ULBVault", "Résultat Alpha obsolète")]);
      });

      expect(host.querySelectorAll(".thinking").length).toBe(0);
      const turns = Array.from(host.querySelectorAll(".turn"));
      expect(turns).toHaveLength(2);
      expect(turns[0].textContent).toContain("Recherche interrompue");
      expect(turns[0].textContent).not.toContain("Résultat Alpha obsolète");
      expect(turns[1].textContent).toContain("Résultat Beta");
    } finally {
      act(() => root.unmount());
      host.remove();
    }
  });
});
