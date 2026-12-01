// @vitest-environment jsdom
import { act, useState } from "react";
import { createRoot } from "react-dom/client";
import { describe, expect, it, vi } from "vitest";
import type { ProfileJson } from "../../ipc/api";
import { Destinations } from "./Destinations";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

function setSelectValue(el: HTMLSelectElement, value: string) {
  const setter = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, "value")!.set!;
  setter.call(el, value);
  el.dispatchEvent(new Event("change", { bubbles: true }));
}

function makeProfile(overrides?: Partial<ProfileJson>): ProfileJson {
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
      {
        id: "ulb",
        path: "~/Obsidian/ULB",
        archive_dir: "99-Archives",
        inbox_dir: "00-Entrees",
        sensitivity: "public",
        policy: "auto",
        auto_threshold: 0.8,
        git_snapshot: true,
        folders: {},
      },
    ],
    watchers: [],
    providers: [],
    llm: { policy: "local_only", routing: {}, local_fallback: true },
    routing: { rules: [] },
    redact: { extra_patterns: [], entropy: true },
    app: { ascii_background: false, updates: false, language: "fr", default_pipeline: "default", preview_prompts: false, thermal_mode: "balanced" },
    ...overrides,
  };
}

describe("Destinations rules editing (VK-102)", () => {
  it("efface folder lors du passage route -> skip et affiche (choisir un dossier)", async () => {
    let latest = makeProfile({
      routing: {
        rules: [{ pattern: "facture", on: "name", action: "route", vault: "perso", folder: "01-Notes" }],
      },
    });

    function Harness() {
      const [p, setP] = useState(latest);
      return (
        <Destinations
          p={p}
          setP={(next) => {
            latest = next;
            setP(next);
          }}
          go={vi.fn()}
        />
      );
    }

    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);

    try {
      await act(async () => {
        root.render(<Harness />);
      });

      const folderSelect = host.querySelector('select[aria-label="Dossier"]') as HTMLSelectElement;
      const options = Array.from(folderSelect.options).map((o) => o.textContent);
      expect(options[0]).toBe("(choisir un dossier)");
      expect(options).toContain("01-Notes");
      expect(options).toContain("00-Inbox");

      const actionSelect = host.querySelector('select[aria-label="Action"]') as HTMLSelectElement;
      await act(async () => {
        setSelectValue(actionSelect, "skip");
      });

      expect(latest.routing.rules[0].action).toBe("skip");
      expect(latest.routing.rules[0].folder).toBeUndefined();
      expect(folderSelect.disabled).toBe(true);
    } finally {
      act(() => root.unmount());
      host.remove();
    }
  });

  it("réinitialise un dossier incompatible au changement de coffre (incluant inbox_dir)", async () => {
    let latest = makeProfile({
      routing: {
        rules: [{ pattern: "cours", on: "name", action: "route", vault: "perso", folder: "01-Notes" }],
      },
    });

    function Harness() {
      const [p, setP] = useState(latest);
      return (
        <Destinations
          p={p}
          setP={(next) => {
            latest = next;
            setP(next);
          }}
          go={vi.fn()}
        />
      );
    }

    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);

    try {
      await act(async () => {
        root.render(<Harness />);
      });

      const vaultSelect = host.querySelector('select[aria-label="Coffre"]') as HTMLSelectElement;
      await act(async () => {
        setSelectValue(vaultSelect, "ulb");
      });

      // ulb has folders: {} and inbox_dir: "00-Entrees"
      expect(latest.routing.rules[0].vault).toBe("ulb");
      expect(latest.routing.rules[0].folder).toBe("00-Entrees");

      const folderSelect = host.querySelector('select[aria-label="Dossier"]') as HTMLSelectElement;
      const options = Array.from(folderSelect.options).map((o) => o.value);
      expect(options).toContain("00-Entrees");
      expect(options).not.toContain("01-Notes");
    } finally {
      act(() => root.unmount());
      host.remove();
    }
  });

  it("+ Règle préremplit un dossier valide (y compris inbox_dir si folders est vide)", async () => {
    const ulbFirst = makeProfile({
      vaults: [
        {
          id: "ulb",
          path: "~/Obsidian/ULB",
          archive_dir: "99-Archives",
          inbox_dir: "00-Entrees",
          sensitivity: "public",
          policy: "auto",
          auto_threshold: 0.8,
          git_snapshot: true,
          folders: {},
        },
      ],
    });
    let latest = ulbFirst;

    function Harness() {
      const [p, setP] = useState(latest);
      return (
        <Destinations
          p={p}
          setP={(next) => {
            latest = next;
            setP(next);
          }}
          go={vi.fn()}
        />
      );
    }

    const host = document.createElement("div");
    document.body.append(host);
    const root = createRoot(host);

    try {
      await act(async () => {
        root.render(<Harness />);
      });

      const addBtn = Array.from(host.querySelectorAll("button")).find((b) => /\+ règle/i.test(b.textContent ?? ""))!;
      await act(async () => {
        addBtn.click();
      });

      expect(latest.routing.rules).toHaveLength(1);
      expect(latest.routing.rules[0]).toMatchObject({
        action: "route",
        vault: "ulb",
        folder: "00-Entrees",
      });
    } finally {
      act(() => root.unmount());
      host.remove();
    }
  });
});
