// @vitest-environment jsdom
import { act } from "react";
import { createRoot } from "react-dom/client";
import { describe, expect, it, vi } from "vitest";
import type { HistoryDiff, HistoryEntry, UndoReport } from "../../ipc/api";

const state = vi.hoisted(() => ({ store: {} }));
vi.mock("../../store", () => ({ useVk: () => state.store }));

import { History } from "./History";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const multiVaultEntry: HistoryEntry = {
  job_id: "job-mv",
  source_name: "notes-communes.md",
  state: "applied",
  updated_at: "2026-12-01T10:00:00Z",
  vault_id: "etude",
  vault_name: "ULBVault",
  last_error: null,
  files: [
    { vault: "etude", vault_name: "ULBVault", path: "01-Cours/Note.md", kind: "created", reverted: false },
    { vault: "perso", vault_name: "PersonalVault", path: "01-Cours/Note.md", kind: "modified", reverted: false },
  ],
};

describe("History (VK-17 & VK-10)", () => {
  it("distingue deux fichiers au même chemin relatif dans deux coffres, passe f.vault à historyDiff/openInObsidian et différencie supprimé vs modifié", async () => {
    const historyDiff = vi.fn(async (_job: string, path: string, vault?: string): Promise<HistoryDiff> => {
      if (vault === "etude") {
        return { vault: "etude", path, kind: "created", before: "avant", after: null, changed_since: true };
      }
      return { vault: "perso", path, kind: "modified", before: "v1", after: "v2-edite", changed_since: true };
    });
    const openInObsidian = vi.fn(async () => {});
    const undoJob = vi.fn(async (): Promise<UndoReport> => ({
      reverted: 1,
      reverted_paths: ["01-Cours/Note.md"],
      conflicts: ["perso:01-Cours/Note.md"],
      errors: [],
    }));
    const toast = vi.fn();

    state.store = {
      jobs: [],
      toast,
      refresh: vi.fn(),
      b: {
        history: vi.fn(async () => [multiVaultEntry]),
        historyDiff,
        openInObsidian,
        undoJob,
      },
    };

    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);

    try {
      await act(async () => {
        root.render(<History go={vi.fn()} ascii={false} setAscii={vi.fn()} focusJobId="job-mv" clearFocusJob={vi.fn()} />);
      });

      // Deux badges de coffres distincts pour le même chemin relatif.
      const fileItems = host.querySelectorAll(".hist-body ul.list > li");
      expect(fileItems.length).toBe(2);
      expect(fileItems[0].textContent).toContain("ULBVault");
      expect(fileItems[1].textContent).toContain("PersonalVault");

      // Clic sur le fichier dans etude -> diff supprimé (`after === null`).
      const etudeDiffBtn = fileItems[0].querySelector("button") as HTMLButtonElement;
      await act(async () => {
        etudeDiffBtn.click();
      });
      expect(historyDiff).toHaveBeenCalledWith("job-mv", "01-Cours/Note.md", "etude");
      expect(host.textContent).toContain("Le fichier a été supprimé du coffre depuis l'écriture.");

      // Clic sur le fichier dans perso -> diff modifié (`after !== null && changed_since`).
      const persoDiffBtn = fileItems[1].querySelector("button") as HTMLButtonElement;
      await act(async () => {
        persoDiffBtn.click();
      });
      expect(historyDiff).toHaveBeenLastCalledWith("job-mv", "01-Cours/Note.md", "perso");
      expect(host.textContent).toContain("Le fichier a été modifié depuis l'écriture.");

      // Clic sur "Ouvrir dans Obsidian" sur le second fichier -> transmet vault="perso".
      const openBtns = Array.from(fileItems[1].querySelectorAll("button")).find((b) =>
        b.textContent?.includes("Ouvrir dans Obsidian"),
      ) as HTMLButtonElement;
      await act(async () => {
        openBtns.click();
      });
      expect(openInObsidian).toHaveBeenCalledWith("job-mv", "01-Cours/Note.md", "perso");

      // VK-10 : Défaire ces écritures affiche un toast warn mentionnant annulés ET conflits.
      const undoBtn = Array.from(host.querySelectorAll("button")).find((b) =>
        b.textContent?.includes("Défaire ces écritures"),
      ) as HTMLButtonElement;
      await act(async () => {
        undoBtn.click();
      });
      expect(undoJob).toHaveBeenCalledWith("job-mv");
      expect(toast).toHaveBeenCalledWith(expect.stringContaining("perso:01-Cours/Note.md"), "warn");
    } finally {
      act(() => root.unmount());
      host.remove();
    }
  });
});
