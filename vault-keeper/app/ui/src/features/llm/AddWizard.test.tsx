// @vitest-environment jsdom
import { act } from "react";
import { createRoot } from "react-dom/client";
import { describe, expect, it, vi } from "vitest";
import type { LlmDetection, ProfileJson } from "../../ipc/api";

const state = vi.hoisted(() => ({ store: {} as Record<string, unknown> }));
vi.mock("../../store", () => ({ useVk: () => state.store }));

import { AddWizard } from "./AddWizard";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

function deferred<T>() {
  let resolve!: (v: T) => void;
  let reject!: (e: unknown) => void;
  const promise = new Promise<T>((res, rej) => {
    resolve = res;
    reject = rej;
  });
  return { promise, resolve, reject };
}

function setInput(el: HTMLInputElement, value: string) {
  Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(el, value);
  el.dispatchEvent(new Event("input", { bubbles: true }));
}

function inputByLabel(host: HTMLElement, labelText: string): HTMLInputElement {
  const label = Array.from(host.querySelectorAll("label")).find((l) => l.textContent?.includes(labelText));
  const input = label?.querySelector("input");
  if (!input) throw new Error(`Champ introuvable : ${labelText}`);
  return input;
}

function buttonByText(host: HTMLElement, text: string): HTMLButtonElement {
  const btn = Array.from(host.querySelectorAll("button")).find((b) => b.textContent?.includes(text));
  if (!btn) throw new Error(`Bouton introuvable : ${text}`);
  return btn;
}

const emptyProfile: ProfileJson = {
  version: 1,
  vaults: [],
  watchers: [],
  providers: [],
  llm: { policy: "local_only", routing: {}, local_fallback: true },
  routing: { rules: [] },
  redact: { extra_patterns: [], entropy: false },
  app: { ascii_background: false, updates: false, language: "fr", default_pipeline: "default", preview_prompts: false, thermal_mode: "auto" },
};

const detectedOllama: LlmDetection = {
  ollama: { reachable: true, base_url: "http://127.0.0.1:11434", models: ["qwen3:4b"], error: null },
  agents: [],
};

describe("AddWizard (VK-80)", () => {
  it("préserve base_url et model_fast saisis par l'utilisateur quand detectLlms se résout ensuite", async () => {
    const det = deferred<LlmDetection>();
    state.store = {
      toast: vi.fn(),
      refresh: vi.fn(),
      b: { detectLlms: vi.fn(() => det.promise), saveProfileJson: vi.fn(), testProvider: vi.fn() },
    };

    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);

    try {
      await act(async () => {
        root.render(<AddWizard profile={emptyProfile} onClose={vi.fn()} />);
      });

      await act(async () => {
        buttonByText(host, "Local").click();
      });

      await act(async () => {
        setInput(inputByLabel(host, "URL de base"), "http://127.0.0.1:9999");
        setInput(inputByLabel(host, "Modèle rapide"), "mon-modele:8b");
      });

      await act(async () => {
        det.resolve(detectedOllama);
      });

      expect(inputByLabel(host, "URL de base").value).toBe("http://127.0.0.1:9999");
      expect(inputByLabel(host, "Modèle rapide").value).toBe("mon-modele:8b");
      expect(host.textContent).toContain("Ollama répond");
    } finally {
      act(() => root.unmount());
      host.remove();
    }
  });

  it("ignore une détection local tardive après ← Retour puis choix de api", async () => {
    const det = deferred<LlmDetection>();
    const saveProfileJson = vi.fn(async (_p: ProfileJson) => {});
    state.store = {
      toast: vi.fn(),
      refresh: vi.fn(async () => {}),
      b: { detectLlms: vi.fn(() => det.promise), saveProfileJson, testProvider: vi.fn() },
    };

    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);

    try {
      await act(async () => {
        root.render(<AddWizard profile={emptyProfile} onClose={vi.fn()} />);
      });

      await act(async () => {
        buttonByText(host, "Local").click();
      });
      await act(async () => {
        buttonByText(host, "← Retour").click();
      });
      await act(async () => {
        buttonByText(host, "API").click();
      });

      await act(async () => {
        det.resolve(detectedOllama);
      });

      expect(host.textContent).toContain("Fournisseur");
      expect(host.textContent).not.toContain("Ollama répond");
      expect(inputByLabel(host, "Identifiant").value).toBe("anthropic");

      await act(async () => {
        buttonByText(host, "Enregistrer et continuer").click();
      });

      expect(saveProfileJson).toHaveBeenCalledTimes(1);
      const saved = saveProfileJson.mock.calls[0][0];
      expect(saved.providers[0].kind).toBe("api");
    } finally {
      act(() => root.unmount());
      host.remove();
    }
  });

  it("ignore une erreur tardive de detectLlms après démontage", async () => {
    const det = deferred<LlmDetection>();
    const toast = vi.fn();
    state.store = {
      toast,
      refresh: vi.fn(),
      b: { detectLlms: vi.fn(() => det.promise), saveProfileJson: vi.fn(), testProvider: vi.fn() },
    };

    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);

    await act(async () => {
      root.render(<AddWizard profile={emptyProfile} onClose={vi.fn()} />);
    });
    await act(async () => {
      buttonByText(host, "Local").click();
    });
    act(() => root.unmount());
    host.remove();

    await act(async () => {
      det.reject(new Error("timeout"));
    });

    expect(toast).not.toHaveBeenCalled();
  });
});
