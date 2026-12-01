// @vitest-environment jsdom
import { act } from "react";
import { createRoot } from "react-dom/client";
import { describe, expect, it, vi } from "vitest";
import type { DropReport, Job } from "../../ipc/api";

const state = vi.hoisted(() => ({ store: {} }));
vi.mock("../../store", () => ({ useVk: () => state.store }));

import { Drop } from "./Drop";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const job = (id: string, name: string): Job => ({
  id,
  kind: "ingest",
  state: "queued",
  stage: "detect",
  source: { origin: { kind: "drop" }, path: `/tmp/${name}`, name, sha256: id },
  attempts: 0,
  priority: 0,
  est_tokens: 100,
  vault: "etude",
  pipeline: "default",
  last_error: null,
  created_at: "2026-12-01T10:00:00Z",
  updated_at: "2026-12-01T10:00:00Z",
  acked_at: null,
});

describe("Drop (VK-05)", () => {
  it("rend distinctement ajouts, doublons, dossiers, refus motivés et troncature sur un lot mixte", async () => {
    const report: DropReport = {
      added: [job("j1", "cours.pdf")],
      duplicates: [job("j2", "deja-vu.pdf")],
      directories: ["/tmp/mon-dossier"],
      rejected: [{ path: "/tmp/secret.exe", reason: "extension non supportée" }],
      truncated: 12,
    };
    const submitPaths = vi.fn(async () => report);
    const toast = vi.fn();

    state.store = {
      jobs: [],
      globalPaused: false,
      status: { vaults: [["etude", "~/Obsidian/ULBVault", true]] },
      setHover: vi.fn(),
      toast,
      b: { submitPaths },
    };

    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);

    try {
      await act(async () => {
        root.render(<Drop go={vi.fn()} ascii={false} setAscii={vi.fn()} />);
      });

      // Bascule sur l'onglet Chemins, saisit un lot mixte et soumet.
      const pathsTab = host.querySelector("#dp-tab-paths") as HTMLButtonElement;
      await act(async () => {
        pathsTab.click();
      });

      const ta = host.querySelector("#dp-paths") as HTMLTextAreaElement;
      await act(async () => {
        const setter = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")!.set!;
        setter.call(ta, "/tmp/cours.pdf\n/tmp/deja-vu.pdf\n/tmp/mon-dossier\n/tmp/secret.exe");
        ta.dispatchEvent(new Event("input", { bubbles: true }));
      });

      const addBtn = Array.from(host.querySelectorAll("button")).find((b) =>
        b.textContent?.includes("Ajouter 4 fichiers"),
      ) as HTMLButtonElement;
      expect(addBtn).toBeTruthy();

      await act(async () => {
        addBtn.click();
      });

      expect(submitPaths).toHaveBeenCalledTimes(1);
      expect(host.textContent).toContain("1 fichier(s) ajouté(s)");
      expect(host.textContent).toContain("cours.pdf");
      expect(host.textContent).toContain("1 doublon(s) déjà connu(s)");
      expect(host.textContent).toContain("deja-vu.pdf");
      expect(host.textContent).toContain("1 dossier(s) ignoré(s)");
      expect(host.textContent).toContain("/tmp/mon-dossier");
      expect(host.textContent).toContain("1 fichier(s) refusé(s)");
      expect(host.textContent).toContain("extension non supportée");
      expect(host.textContent).toContain("12 élément(s) supplémentaire(s)");

      const [toastMsg, toastLevel] = toast.mock.calls.at(-1)!;
      expect(toastLevel).toBe("warn");
      expect(toastMsg).toContain("1 fichier(s) ajouté(s)");
      expect(toastMsg).toContain("1 refusé(s)");
      expect(toastMsg).toContain("12 tronqué(s)");
    } finally {
      act(() => root.unmount());
      host.remove();
    }
  });
});
