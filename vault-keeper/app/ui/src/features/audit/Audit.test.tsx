// @vitest-environment jsdom
import { act } from "react";
import { createRoot } from "react-dom/client";
import { describe, expect, it, vi } from "vitest";

const state = vi.hoisted(() => ({ store: {} as Record<string, unknown> }));
vi.mock("../../store", () => ({ useVk: () => state.store }));

import { Audit } from "./Audit";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

async function renderAudit(updates: boolean) {
  state.store = {
    status: { allowed_hosts: [] },
    b: {
      audit: vi.fn(async () => []),
      profileJson: vi.fn(async () => ({ app: { updates } })),
    },
  };
  const host = document.createElement("div");
  document.body.append(host);
  const root = createRoot(host);
  await act(async () => {
    root.render(<Audit go={vi.fn()} ascii={false} setAscii={vi.fn()} />);
  });
  return {
    host,
    cleanup: () => {
      act(() => root.unmount());
      host.remove();
    },
  };
}

describe("Audit (VK-64)", () => {
  it("indique que les mises à jour sont manuelles même lorsque app.updates vaut true", async () => {
    const { host, cleanup } = await renderAudit(true);
    try {
      const text = host.textContent ?? "";
      expect(text).toContain("Mises à jour manuelles uniquement (GitHub Releases)");
      expect(text).toContain("app.updates");
      expect(text).toContain("aucune vérification ni téléchargement réseau automatique");
      expect(text).not.toContain("Mises à jour automatiques activées");
      expect(text).not.toContain("seule exception réseau");
    } finally {
      cleanup();
    }
  });

  it("indique que les mises à jour sont manuelles lorsque app.updates vaut false", async () => {
    const { host, cleanup } = await renderAudit(false);
    try {
      const text = host.textContent ?? "";
      expect(text).toContain("Mises à jour manuelles uniquement (GitHub Releases)");
      expect(text).toContain("aucune vérification ni téléchargement réseau automatique");
      expect(text).not.toContain("Mises à jour automatiques activées");
      expect(text).not.toContain("seule exception réseau");
    } finally {
      cleanup();
    }
  });
});
