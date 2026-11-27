import { describe, expect, it } from "vitest";
import { mockBackend } from "../../ipc/mock";
import type { ProfileJson } from "../../ipc/api";
import { basename, candidatesOf, defaultVaultId, detectionTitle, feedCount, healthOf, idError, parseFields, pickSelected, refsOf, rolesOf, setRole, summary, swatches } from "./model";

const profile = () => mockBackend().profileJson();

describe("écran Coffres — modèle", () => {
  it("le mock montre trois coffres indépendants", async () => {
    const p = await profile();
    expect(p.vaults.map((v) => v.id)).toEqual(["etude", "perso", "dev"]);
  });

  it("coffre par défaut : explicite, sinon le premier", async () => {
    const p = await profile();
    expect(defaultVaultId(p)).toBe("etude");
    expect(defaultVaultId({ ...p, default_vault: "dev" })).toBe("dev");
    expect(defaultVaultId({ ...p, default_vault: "fantome" })).toBe("etude");
  });

  it("références : sources suivies, règles, rôles de capture", async () => {
    const p = await profile();
    const perso = refsOf(p, "perso");
    expect(perso.rules).toEqual(["facture"]);
    expect(rolesOf(perso)).toEqual(["preferences"]);
    expect(rolesOf(refsOf(p, "dev"))).toEqual(["agent_memory"]);
    expect(refsOf(p, "etude").watchers).toEqual(["ulb"]);
  });

  it("un rôle se déplace d'un coffre à l'autre, sans en toucher d'autres", async () => {
    const p = await profile();
    const moved = setRole(p, "perso", "agent_memory", true);
    expect(moved.capture?.vault).toBe("perso");
    expect(moved.capture?.prefs_vault).toBe("perso");
    expect(refsOf(moved, "dev").agent_memory).toBe(false);
    const off = setRole(moved, "perso", "preferences", false);
    expect(off.capture?.prefs_vault).toBeNull();
    // « par défaut » ne se retire pas, il se donne.
    expect(setRole(p, "etude", "default", false)).toBe(p);
    expect(defaultVaultId(setRole(p, "dev", "default", true))).toBe("dev");
  });

  it("résumé sans le mot « coffre »", async () => {
    const p = await profile();
    const s = summary(p, p.vaults[0]);
    expect(s).toContain("1 source suivie");
    expect(s.toLowerCase()).not.toContain("coffre");
    const lone: ProfileJson = { ...p, watchers: [] };
    expect(summary(lone, p.vaults[0])).toContain("aucune source suivie");
  });

  it("identifiants", () => {
    expect(idError("etude", ["perso"])).toBeNull();
    expect(idError("perso", ["perso"])).toBe("déjà pris");
    expect(idError("mon coffre", [])).not.toBeNull();
  });

  it("détection : un coffre, un parent de coffres, rien", async () => {
    const b = mockBackend();
    const parent = await b.detectVaults("~/Obsidian");
    expect(detectionTitle(parent)).toBe("Ce dossier contient 3 coffres : lesquels ajouter ?");
    expect(candidatesOf(parent).filter((c) => c.already).length).toBe(3);
    const none = await b.detectVaults("~/Documents");
    expect(none.kind).toBe("none");
    expect(candidatesOf(none)).toEqual([]);
  });

  it("ajout, renommage en cascade, retrait refusé tant qu'une source y mène", async () => {
    const b = mockBackend();
    let p = await b.addVaults([{ id: "lecture", path: "~/Obsidian/Lecture", folders: ["01-Livres"] }]);
    expect(p.vaults.map((v) => v.id)).toContain("lecture");
    await expect(b.addVaults([{ id: "lecture", path: "~/x", folders: [] }])).rejects.toThrow();
    p = await b.renameVault("etude", "ulb");
    expect(p.watchers[0].vault).toBe("ulb");
    expect(defaultVaultId(p)).toBe("ulb");
    await expect(b.removeVault("ulb")).rejects.toThrow(/dossier suivi/);
    p = await b.removeVault("lecture");
    expect(p.vaults.map((v) => v.id)).not.toContain("lecture");
  });

  it("champs requis : texte ⇄ liste", () => {
    expect(parseFields(" title, date ,, tags")).toEqual(["title", "date", "tags"]);
  });

  it("liste : nom court, bande de couleurs, état du dossier", async () => {
    const p = await profile();
    expect(basename("~/Obsidian/ULBVault")).toBe("ULBVault");
    expect(basename("C:\\Notes\\Perso\\")).toBe("Perso");
    expect(swatches(p.vaults[0])).toEqual(["#38bdf8", "#a78bfa", null]);
    expect(healthOf(undefined).tone).toBe("unknown");
    expect(healthOf({ exists: false, obsidian: false }).label).toBe("dossier introuvable");
    expect(healthOf({ exists: true, obsidian: false }).tone).toBe("warn");
    expect(healthOf({ exists: true, obsidian: true }).tone).toBe("ok");
  });

  it("sélection : mémorisée si elle existe encore, sinon le coffre par défaut", async () => {
    const p = await profile();
    expect(pickSelected(p, "dev")).toBe("dev");
    expect(pickSelected(p, "fantome")).toBe("etude");
    expect(pickSelected(p, null)).toBe("etude");
    expect(pickSelected({ ...p, vaults: [] }, null)).toBeNull();
  });

  it("entrées d'un coffre : sources, règles et rôles", async () => {
    const p = await profile();
    expect(feedCount(p, "etude")).toBe(2);
    expect(feedCount(p, "perso")).toBe(2);
  });
});
