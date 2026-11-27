// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import type { Backend, Job } from "../../ipc/api";
import { makeFailedJobs } from "../../ipc/fixtures/failures";

const vk = vi.hoisted(() => ({ cur: null as unknown }));
vi.mock("../../store", () => ({ useVk: () => vk.cur }));

import { NotificationsProvider, useNotifications } from "./NotificationsProvider";
import { NotificationCenter } from "./NotificationCenter";
import { Ticker, Toasts, failSegment } from "../../components/Live";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

function fakeBackend(jobs: Job[]) {
  const acks: Array<[string[], boolean]> = [];
  const seen: Array<string | undefined> = [];
  const b = {
    listOpenFailures: async () => jobs.filter((j) => !(j as Job & { acked_at?: string | null }).acked_at),
    ackJobs: async (ids: string[], acked: boolean) => {
      acks.push([ids, acked]);
      return ids.length;
    },
    markNotificationsSeen: async (at?: string) => void seen.push(at),
    retry: async () => {},
    onEvent: async () => () => {},
  } as unknown as Backend;
  return { b, acks, seen };
}

function Opener() {
  const { openCenter } = useNotifications();
  return <button id="opener" onClick={() => openCenter()}>ouvrir</button>;
}

let root: Root;
let host: HTMLDivElement;
const flush = () => act(async () => { await new Promise((r) => setTimeout(r, 0)); });
const q = (sel: string) => host.querySelector<HTMLElement>(sel);
const qa = (sel: string) => [...host.querySelectorAll<HTMLElement>(sel)];
const byText = (sel: string, text: string) => qa(sel).find((e) => e.textContent?.includes(text));
const click = (el: HTMLElement | undefined | null) => act(async () => { el!.click(); });

async function mount(n = 320, feed: unknown[] = []) {
  const jobs = makeFailedJobs(n);
  const fb = fakeBackend(jobs);
  vk.cur = { b: fb.b, status: { failed_open: n, notif_seen_at: null, vaults: [], providers: [] }, jobs: [], feed };
  await act(async () => {
    root.render(
      <NotificationsProvider>
        <Opener />
        <NotificationCenter />
        <Toasts />
        <Ticker />
      </NotificationsProvider>,
    );
  });
  await flush();
  return { jobs, ...fb };
}

beforeEach(() => {
  host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
});
afterEach(() => {
  act(() => root.unmount());
  host.remove();
});

describe("<NotificationCenter>", () => {
  it("affiche des groupes repliés, pas 320 lignes", async () => {
    await mount();
    await click(q("#opener"));
    const dlg = q('[role="dialog"]')!;
    expect(dlg.getAttribute("aria-labelledby")).toBe("nc-title");
    const heads = qa("[data-nc-head]");
    expect(heads.length).toBeGreaterThanOrEqual(5);
    expect(heads.length).toBeLessThanOrEqual(9);
    expect(heads.every((h) => h.getAttribute("aria-expanded") === "false")).toBe(true);
    expect(qa("[data-nc-row]").length).toBe(0);
    expect(q(".nc-count")!.textContent).toContain("320");
  });

  it("déplier un groupe affiche 50 lignes puis pagine", async () => {
    await mount();
    await click(q("#opener"));
    await click(qa("[data-nc-head]")[0]);
    expect(qa("[data-nc-head]")[0].getAttribute("aria-expanded")).toBe("true");
    expect(qa("[data-nc-row]").length).toBe(50);
    expect(q("pre")).toBeNull(); // détail fermé : aucun <pre> monté
    await click(byText("button", "Afficher 50 de plus"));
    expect(qa("[data-nc-row]").length).toBe(100);
  });

  it("Effacer le groupe → ackJobs(ids, true), retiré ; Annuler → ackJobs(ids, false), rétabli", async () => {
    const { acks } = await mount();
    await click(q("#opener"));
    const before = qa("[data-nc-head]").length;
    await click(byText(".nc-acts button", "Effacer"));
    expect(acks).toHaveLength(1);
    expect(acks[0][1]).toBe(true);
    const n = acks[0][0].length;
    expect(n).toBeGreaterThan(200);
    expect(qa("[data-nc-head]").length).toBe(before - 1);
    expect(q(".toasts")!.textContent).toContain(`${n} notifications effacées`);
    await click(byText(".toasts button", "Annuler"));
    await flush();
    expect(acks).toHaveLength(2);
    expect(acks[1]).toEqual([acks[0][0], false]);
    expect(qa("[data-nc-head]").length).toBe(before);
  });

  it("Échap ferme et rend le focus au déclencheur", async () => {
    const { seen } = await mount();
    const opener = q("#opener")!;
    opener.focus();
    await click(opener);
    expect(q('[role="dialog"]')).not.toBeNull();
    await act(async () => { document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true })); });
    await act(async () => { await new Promise((r) => setTimeout(r, 5)); });
    expect(q('[role="dialog"]')).toBeNull();
    expect(document.activeElement).toBe(opener);
    expect(seen).toHaveLength(1); // fermeture → horizon « lu »
  });

  it("↑/↓ passent d'un groupe à l'autre ; Entrée (clic) déplie", async () => {
    await mount();
    await click(q("#opener"));
    const heads = qa("[data-nc-head]");
    heads[0].focus();
    await act(async () => { heads[0].dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true })); });
    expect(document.activeElement).toBe(heads[1]);
    await act(async () => { heads[1].dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight", bubbles: true })); });
    expect(heads[1].getAttribute("aria-expanded")).toBe("true");
  });

  it("filtres Tout / Erreurs / Infos avec compteurs", async () => {
    await mount(40, [{ at: Date.now(), text: "Pause activée", level: "info" }]);
    await click(q("#opener"));
    const tabs = qa('[role="tab"]');
    expect(tabs.map((t) => t.textContent)).toEqual(["Tout 41", "Erreurs 40", "Infos 1"]);
    await click(tabs[2]);
    expect(qa("[data-nc-head]")).toHaveLength(1);
    await click(tabs[1]);
    expect(qa("[data-nc-head]").every((h) => !h.textContent?.includes("Informations"))).toBe(true);
  });
});

describe("barre d'état", () => {
  it("segment « N échecs · voir » ouvre le tiroir ; absent à 0", async () => {
    expect(failSegment(0)).toBeNull();
    expect(failSegment(1)).toBe("1 échec · voir");
    await mount(208);
    const seg = q(".ticker-fail")!;
    expect(seg.textContent).toContain("208 échecs · voir");
    expect(q(".ticker-roll")!.textContent).not.toContain("tesseract");
    await click(seg);
    expect(q('[role="dialog"]')).not.toBeNull();
  });

  it("aucun segment sans échec", async () => {
    await mount(0);
    expect(q(".ticker-fail")).toBeNull();
  });
});
