// @vitest-environment jsdom
import { act } from "react";
import { createRoot } from "react-dom/client";
import { describe, expect, it, vi } from "vitest";
import type { PresetDiff, PresetInfo, ProfileJson } from "../../ipc/api";

const state = vi.hoisted(() => ({ store: {} as Record<string, unknown> }));
vi.mock("../../store", () => ({ useVk: () => state.store }));

import { Routing } from "./Routing";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

function setSelectValue(el: HTMLSelectElement, value: string) {
  const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value")!.set!;
  setter.call(el, value);
  el.dispatchEvent(new Event("change", { bubbles: true }));
}

function makeProfile(): ProfileJson {
  return {
    version: 2,
    default_vault: "perso",
    vaults: [
      {
        id: "perso",
        path: "~/Obsidian/Perso",
        archive_dir: "99-Archives",
        inbox_dir: "00-Inbox",
        sensitivity: "private",
        policy: "review",
        auto_threshold: 0.8,
        git_snapshot: true,
        folders: { "01-Notes": {} },
      },
    ],
    watchers: [],
    providers: [
      { id: "claude", kind: "api", timeout_s: 30 },
      { id: "openai", kind: "api", timeout_s: 30 },
    ],
    llm: {
      policy: "cloud_first",
      routing: {},
      local_fallback: true,
      routes: [
        {
          name: "cours-maths",
          when: { kind: "cours" },
          provider: "claude",
          model: "claude-sonnet-4",
          review: { provider: "claude", model: "claude-opus-4", mode: "vote" },
        },
      ],
    },
    routing: {
      rules: [{ pattern: "^cours", on: "name", action: "route", vault: "perso", folder: "01-Notes" }],
    },
    redact: { extra_patterns: [], entropy: true },
    app: { ascii_background: false, updates: false, language: "fr", default_pipeline: "default", preview_prompts: false, thermal_mode: "balanced" },
  };
}

describe("Routing review.model preservation, preset refresh & error fallback (VK-108)", () => {
  it("préserve review.model et review.mode lors du changement de fournisseur relecteur", async () => {
    const saveProfileJson = vi.fn(async () => {});
    state.store = {
      toast: vi.fn(),
      b: {
        profileJson: async () => makeProfile(),
        saveProfileJson,
        listPresets: vi.fn(async () => []),
      },
    };

    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);

    try {
      await act(async () => {
        root.render(<Routing go={vi.fn()} ascii={false} setAscii={vi.fn()} />);
      });

      const modelsTab = Array.from(host.querySelectorAll("button")).find((b) => /quel modèle/i.test(b.textContent ?? ""))!;
      await act(async () => {
        modelsTab.click();
      });

      const reviewerSelect = host.querySelector('select[aria-label="Relecteur"]') as HTMLSelectElement;
      expect(reviewerSelect.value).toBe("claude");

      await act(async () => {
        setSelectValue(reviewerSelect, "openai");
      });

      const saveBtn = Array.from(host.querySelectorAll("button")).find((b) => /^enregistrer$/i.test(b.textContent?.trim() ?? ""))!;
      await act(async () => {
        saveBtn.click();
      });

      expect(saveProfileJson).toHaveBeenCalledTimes(1);
      const saved = (saveProfileJson.mock.calls as unknown as [ProfileJson][])[0][0];
      expect(saved.llm.routes?.[0].review).toEqual({
        provider: "openai",
        model: "claude-opus-4",
        mode: "vote",
      });
    } finally {
      act(() => root.unmount());
      host.remove();
    }
  });

  it("rafraîchit la liste des presets et ferme l'aperçu obsolète après enregistrement des règles", async () => {
    const preset: PresetInfo = {
      id: "etudiant",
      name: "Étudiant",
      summary: "Cours et examens",
      audience: "Université",
      folders: 2,
      rules: 1,
      applied: false,
    };
    const diff: PresetDiff = {
      id: "etudiant",
      name: "Étudiant",
      added_folders: ["02-Cours"],
      kept_folders: [],
      added_rules: [{ pattern: "cours", folder: "02-Cours", write_action: null }],
      skipped_rules: 0,
    };
    const listPresets = vi.fn(async () => [preset]);
    const previewPreset = vi.fn(async () => diff);
    const saveProfileJson = vi.fn(async () => {});

    state.store = {
      toast: vi.fn(),
      b: {
        profileJson: async () => makeProfile(),
        saveProfileJson,
        listPresets,
        previewPreset,
      },
    };

    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);

    try {
      await act(async () => {
        root.render(<Routing go={vi.fn()} ascii={false} setAscii={vi.fn()} />);
      });

      expect(listPresets).toHaveBeenCalledTimes(1);

      // Open preset preview
      const previewBtn = host.querySelector('button[aria-label="Ajouter Étudiant"]') as HTMLButtonElement;
      await act(async () => {
        previewBtn.click();
      });
      expect(host.querySelector(".preset-preview")).toBeTruthy();

      // Edit a routing rule and save
      const addRuleBtn = Array.from(host.querySelectorAll("button")).find((b) => /\+ règle/i.test(b.textContent ?? ""))!;
      await act(async () => {
        addRuleBtn.click();
      });

      const saveBtn = Array.from(host.querySelectorAll("button")).find((b) => /^enregistrer$/i.test(b.textContent?.trim() ?? ""))!;
      await act(async () => {
        saveBtn.click();
      });

      expect(saveProfileJson).toHaveBeenCalledTimes(1);
      expect(listPresets).toHaveBeenCalledTimes(2);
      expect(host.querySelector(".preset-preview")).toBeNull();
    } finally {
      act(() => root.unmount());
      host.remove();
    }
  });

  it("affiche une erreur au lieu de rester bloqué sur le squelette si profileJson échoue", async () => {
    const toast = vi.fn();
    state.store = {
      toast,
      b: {
        profileJson: async () => {
          throw new Error("profile read failed");
        },
        listPresets: vi.fn(async () => []),
      },
    };

    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);

    try {
      await act(async () => {
        root.render(<Routing go={vi.fn()} ascii={false} setAscii={vi.fn()} />);
      });

      expect(host.querySelector(".skeleton")).toBeNull();
      const alert = host.querySelector('[role="alert"]');
      expect(alert?.textContent).toContain("profile read failed");
      expect(toast).toHaveBeenCalledWith(expect.stringContaining("profile read failed"), "error");
    } finally {
      act(() => root.unmount());
      host.remove();
    }
  });

  it("laisse accéder immédiatement à la page Aiguillage avec une animation de chargement tant que profileJson n'est pas arrivé", async () => {
    let resolveProfile!: (p: ProfileJson) => void;
    const pendingProfile = new Promise<ProfileJson>((r) => {
      resolveProfile = r;
    });

    state.store = {
      toast: vi.fn(),
      b: {
        profileJson: () => pendingProfile,
        listPresets: vi.fn(async () => []),
      },
    };

    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);

    try {
      await act(async () => {
        root.render(<Routing go={vi.fn()} ascii={false} setAscii={vi.fn()} />);
      });

      // La page est déjà accessible (onglets, presets, simulateur) avec un indicateur léger dans le panneau manquant.
      expect(host.textContent).toContain("Où ranger");
      expect(host.textContent).toContain("Quel modèle");
      expect(host.textContent).toContain("Tester un fichier");
      expect(host.querySelector(".loading-block")).not.toBeNull();

      await act(async () => {
        resolveProfile(makeProfile());
      });

      expect(host.querySelector(".loading-block")).toBeNull();
      expect(host.textContent).toContain("+ Règle");
      expect(host.querySelector("table")).not.toBeNull();
    } finally {
      act(() => root.unmount());
      host.remove();
    }
  });
});
