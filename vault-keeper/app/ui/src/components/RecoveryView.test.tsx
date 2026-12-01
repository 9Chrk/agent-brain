// @vitest-environment jsdom
import { act } from "react";
import { createRoot } from "react-dom/client";
import { describe, expect, it, vi } from "vitest";
import type { Backend, StartupRecovery } from "../ipc/api";
import { RecoveryView } from "./RecoveryView";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

describe("RecoveryView (VK-40)", () => {
  it("charge le profil TOML brut et appelle repairProfile quand can_edit_profile est vrai", async () => {
    const readRawProfile = vi.fn(async () => "version = 2\n[broken");
    const repairProfile = vi.fn(async () => {});
    const onRecovered = vi.fn();
    const recovery: StartupRecovery = {
      kind: "profile_parse",
      message: "expected `]` on line 2",
      profile_path: "/home/user/.config/vault-keeper/profile.toml",
      can_edit_profile: true,
    };
    const b = { readRawProfile, repairProfile } as unknown as Backend;

    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);

    try {
      await act(async () => {
        root.render(<RecoveryView recovery={recovery} b={b} onRecovered={onRecovered} />);
      });

      expect(readRawProfile).toHaveBeenCalledTimes(1);
      expect(host.textContent).toContain("profile_parse");
      expect(host.textContent).toContain("expected `]` on line 2");
      expect(host.textContent).toContain("/home/user/.config/vault-keeper/profile.toml");
      expect(host.textContent).toContain("sauvegarde automatique");

      const ta = host.querySelector("#recovery-profile-toml") as HTMLTextAreaElement;
      expect(ta).toBeTruthy();
      expect(ta.value).toBe("version = 2\n[broken");

      await act(async () => {
        const setter = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")!.set!;
        setter.call(ta, "version = 2\n");
        ta.dispatchEvent(new Event("input", { bubbles: true }));
      });

      const saveBtn = Array.from(host.querySelectorAll("button")).find((btn) =>
        btn.textContent?.includes("Sauvegarder et relancer"),
      ) as HTMLButtonElement;
      expect(saveBtn).toBeTruthy();

      await act(async () => {
        saveBtn.click();
      });

      expect(repairProfile).toHaveBeenCalledWith("version = 2\n");
      expect(onRecovered).toHaveBeenCalledTimes(1);
    } finally {
      act(() => root.unmount());
      host.remove();
    }
  });

  it("affiche le diagnostic SQLite sans éditeur de profil quand kind === 'queue_open'", async () => {
    const readRawProfile = vi.fn(async () => "");
    const recovery: StartupRecovery = {
      kind: "queue_open",
      message: "database disk image is malformed",
      profile_path: "/home/user/.config/vault-keeper/profile.toml",
      can_edit_profile: false,
    };
    const b = { readRawProfile } as unknown as Backend;

    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);

    try {
      await act(async () => {
        root.render(<RecoveryView recovery={recovery} b={b} onRecovered={vi.fn()} />);
      });

      expect(readRawProfile).not.toHaveBeenCalled();
      expect(host.querySelector("textarea")).toBeNull();
      expect(host.textContent).toContain("queue_open");
      expect(host.textContent).toContain("SQLite");
      expect(host.textContent).toContain("database disk image is malformed");
    } finally {
      act(() => root.unmount());
      host.remove();
    }
  });
});
