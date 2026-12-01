// @vitest-environment jsdom
import { act } from "react";
import { createRoot } from "react-dom/client";
import { describe, expect, it, vi } from "vitest";
import type { ProfileJson, ProviderStatus } from "../../ipc/api";

const state = vi.hoisted(() => ({ store: {} }));
vi.mock("../../store", () => ({ useVk: () => state.store }));

import { Llm } from "./Llm";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const baseProfile: ProfileJson = {
  version: 2,
  vaults: [],
  watchers: [],
  providers: [
    { id: "anthropic", kind: "api", flavor: "anthropic", model_fast: "claude", timeout_s: 120 },
    { id: "openai", kind: "api", flavor: "openai", model_fast: "gpt", timeout_s: 120 },
  ],
  llm: { policy: "local_first", routing: {}, local_fallback: true },
  routing: { rules: [] },
  redact: { extra_patterns: [], entropy: true },
  app: { ascii_background: false, updates: false, language: "fr", default_pipeline: "default", preview_prompts: false, thermal_mode: "balanced" },
};

describe("Llm (VK-37 & VK-48)", () => {
  it("distingue key_error de clé absente, permet de confirmer key_needs_confirm et de choisir conservation/suppression de la clé", async () => {
    const confirmSecretBinding = vi.fn(async () => {});
    const removeProvider = vi.fn(async () => {});
    const toast = vi.fn();
    const refresh = vi.fn(async () => {});

    const providers: ProviderStatus[] = [
      {
        id: "anthropic",
        kind: "api",
        model: "claude",
        paused: false,
        enabled: true,
        priority: 10,
        has_key: false,
        key_error: "keychain locked (-25308)",
        key_needs_confirm: true,
        tokens_today: 0,
        cost_today: 0,
        tokens_month: 0,
        cost_month: 0,
        calls_today: 0,
      },
      {
        id: "openai",
        kind: "api",
        model: "gpt",
        paused: false,
        enabled: true,
        priority: 20,
        has_key: false,
        key_error: null,
        key_needs_confirm: false,
        tokens_today: 0,
        cost_today: 0,
        tokens_month: 0,
        cost_month: 0,
        calls_today: 0,
      },
    ];

    state.store = {
      status: { providers },
      toast,
      refresh,
      b: {
        recentUsage: async () => [],
        profileJson: async () => baseProfile,
        confirmSecretBinding,
        removeProvider,
      },
    };

    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);

    try {
      await act(async () => {
        root.render(<Llm />);
      });

      const cards = host.querySelectorAll("article.llm-card");
      expect(cards.length).toBe(2);

      // Carte 1 (anthropic) : trousseau indisponible (PAS "clé manquante") + bannière confirmation.
      expect(cards[0].textContent).toContain("trousseau indisponible");
      expect(cards[0].textContent).toContain("keychain locked (-25308)");
      expect(cards[0].textContent).not.toContain("clé manquante");

      // Carte 2 (openai) : clé manquante distincte.
      expect(cards[1].textContent).toContain("clé manquante");
      expect(cards[1].textContent).not.toContain("trousseau indisponible");

      // Confirmer la clé sur anthropic (VK-48).
      const confirmBtn = Array.from(cards[0].querySelectorAll("button")).find((b) =>
        b.textContent?.includes("Confirmer la clé"),
      ) as HTMLButtonElement;
      expect(confirmBtn).toBeTruthy();
      await act(async () => {
        confirmBtn.click();
      });
      expect(confirmSecretBinding).toHaveBeenCalledWith("anthropic");

      // Suppression avec choix explicite garder vs supprimer la clé.
      const deleteBtn = Array.from(cards[0].querySelectorAll("button")).find((b) => b.textContent === "Supprimer") as HTMLButtonElement;
      await act(async () => {
        deleteBtn.click();
      });
      const keepKeyBtn = Array.from(cards[0].querySelectorAll("button")).find((b) =>
        b.textContent?.includes("garder la clé"),
      ) as HTMLButtonElement;
      const dropKeyBtn = Array.from(cards[0].querySelectorAll("button")).find((b) =>
        b.textContent?.includes("supprimer la clé"),
      ) as HTMLButtonElement;
      expect(keepKeyBtn).toBeTruthy();
      expect(dropKeyBtn).toBeTruthy();

      await act(async () => {
        dropKeyBtn.click();
      });
      expect(removeProvider).toHaveBeenCalledWith("anthropic", true);
    } finally {
      act(() => root.unmount());
      host.remove();
    }
  });
});
