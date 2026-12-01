// @vitest-environment jsdom
import { act } from "react";
import { createRoot } from "react-dom/client";
import { describe, expect, it, vi } from "vitest";

const state = vi.hoisted(() => ({ store: {} as Record<string, unknown> }));
vi.mock("../../store", () => ({ useVk: () => state.store }));

import { Settings } from "./Settings";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

function setTextareaValue(el: HTMLTextAreaElement, value: string) {
  const setter = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")!.set!;
  setter.call(el, value);
  el.dispatchEvent(new Event("input", { bubbles: true }));
}

function findSaveButton(host: HTMLElement): HTMLButtonElement {
  const btn = Array.from(host.querySelectorAll("button")).find((b) =>
    /valider et enregistrer/i.test(b.textContent ?? ""),
  );
  if (!btn) throw new Error("Save button not found");
  return btn;
}

describe("Settings profile TOML loading & save guard (VK-101)", () => {
  it("désactive le bouton avant résolution de getProfile puis l'active avec du TOML non vide", async () => {
    let resolveProfile!: (val: string) => void;
    const pending = new Promise<string>((res) => {
      resolveProfile = res;
    });
    const saveProfile = vi.fn(async () => {});
    const toast = vi.fn();
    const refresh = vi.fn();

    state.store = {
      toast,
      refresh,
      startTour: vi.fn(),
      b: {
        getProfile: vi.fn(() => pending),
        saveProfile,
      },
    };

    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);

    try {
      await act(async () => {
        root.render(<Settings go={vi.fn()} ascii={false} setAscii={vi.fn()} />);
      });

      const saveBtn = findSaveButton(host);
      expect(saveBtn.disabled).toBe(true);

      await act(async () => {
        resolveProfile('version = 2\ndefault_vault = "perso"\n');
        await pending;
      });

      expect(saveBtn.disabled).toBe(false);
      const ta = host.querySelector('textarea[aria-label="Profil TOML"]') as HTMLTextAreaElement;
      expect(ta.value).toContain("version = 2");

      // Clearing TOML to whitespace disables saving again
      await act(async () => {
        setTextareaValue(ta, "   \n  ");
      });
      expect(saveBtn.disabled).toBe(true);

      // Restoring valid TOML re-enables and allows saveProfile
      await act(async () => {
        setTextareaValue(ta, "version = 2\n");
      });
      expect(saveBtn.disabled).toBe(false);

      await act(async () => {
        saveBtn.click();
      });
      expect(saveProfile).toHaveBeenCalledWith("version = 2\n");
    } finally {
      act(() => root.unmount());
      host.remove();
    }
  });

  it("garde le bouton désactivé et affiche une erreur quand getProfile échoue", async () => {
    const toast = vi.fn();
    const saveProfile = vi.fn(async () => {});
    state.store = {
      toast,
      refresh: vi.fn(),
      startTour: vi.fn(),
      b: {
        getProfile: vi.fn(async () => {
          throw new Error("permission denied on profile.toml");
        }),
        saveProfile,
      },
    };

    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);

    try {
      await act(async () => {
        root.render(<Settings go={vi.fn()} ascii={false} setAscii={vi.fn()} />);
      });

      const saveBtn = findSaveButton(host);
      expect(saveBtn.disabled).toBe(true);

      const alert = host.querySelector('[role="alert"]');
      expect(alert?.textContent).toContain("permission denied on profile.toml");
      expect(toast).toHaveBeenCalledWith(expect.stringContaining("permission denied on profile.toml"), "error");

      // Even if user types into textarea while loadError is active, save remains disabled
      const ta = host.querySelector('textarea[aria-label="Profil TOML"]') as HTMLTextAreaElement;
      await act(async () => {
        setTextareaValue(ta, "version = 2");
      });
      expect(saveBtn.disabled).toBe(true);
      expect(saveProfile).not.toHaveBeenCalled();
    } finally {
      act(() => root.unmount());
      host.remove();
    }
  });
});
