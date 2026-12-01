import { describe, expect, it } from "vitest";
import type { CortexGraphData, Job } from "../../../ipc/api";
import { MOCK_CORTEX } from "../../../ipc/mock-cortex";
import { buildDust, corticalFold, evaluateHemisphere, mulberry32, projectDirection } from "./anatomy";
import { buildGraph, buildGraphFromReal, cortexActivity, cortexFromVaults, nodeForJob, edgeStates, ghostHubs, hopsFrom, jobNode, labelNeighbors, placeLabels, snapshot, sparkPaths, sparks } from "./graph";

describe("anatomie", () => {
  it("mulberry32 est déterministe et dans [0, 1)", () => {
    const a = mulberry32(42);
    const b = mulberry32(42);
    for (let i = 0; i < 50; i++) {
      const v = a();
      expect(v).toBe(b());
      expect(v).toBeGreaterThanOrEqual(0);
      expect(v).toBeLessThan(1);
    }
  });
  it("les plis restent dans [0, 1]", () => {
    for (let i = 0; i < 200; i++) {
      const f = corticalFold(Math.sin(i) * 2, Math.cos(i * 1.3), i / 50);
      expect(f).toBeGreaterThanOrEqual(0);
      expect(f).toBeLessThanOrEqual(1);
    }
  });
  it("garde la scissure entre les hémisphères", () => {
    for (let i = 0; i < 100; i++) {
      const u = (i / 100) * 2 - 1;
      expect(evaluateHemisphere(1, u, 0.3, 0.2).x).toBeGreaterThan(0.04);
      expect(evaluateHemisphere(-1, u, 0.3, 0.2).x).toBeLessThan(-0.04);
    }
  });
  it("place le cervelet derrière et sous le cerveau", () => {
    const p = projectDirection([0.3, -0.5, -1], 0, "cerebellum");
    expect(p.z).toBeLessThan(-0.5);
    expect(p.y).toBeLessThan(-0.4);
  });
  it("génère un nuage déterministe dans une boîte raisonnable", () => {
    const a = buildDust(7, 0.05);
    const b = buildDust(7, 0.05);
    expect(a.count).toBeGreaterThan(500);
    expect(Array.from(a.positions)).toEqual(Array.from(b.positions));
    for (let i = 0; i < a.positions.length; i++) expect(Math.abs(a.positions[i])).toBeLessThan(2);
    expect(new Set(a.kinds)).toEqual(new Set([0, 1, 2]));
  });
});

describe("graphe des notes (données d'exemple)", () => {
  const g = buildGraph(MOCK_CORTEX);
  it("crée 260 nœuds et des arêtes sans doublon", () => {
    expect(g.nodes.length).toBe(260);
    const keys = g.edges.map((e) => `${e.a}:${e.b}`);
    expect(new Set(keys).size).toBe(keys.length);
    expect(g.edges.length).toBeLessThanOrEqual(520 + MOCK_CORTEX.bridges.length);
    g.edges.forEach((e) => expect(e.a).toBeLessThan(e.b));
  });
  it("suit les 3 coffres de l'exemple (perso, dev, étude)", () => {
    expect(MOCK_CORTEX.domains.map((d) => d.id)).toEqual(["perso", "dev", "etude"]);
  });
  it("relie chaque satellite à son pôle, met au point le pôle demandé", () => {
    for (const n of g.nodes) if (!n.isHub) expect(n.neighbors.has(n.parentHubIndex!)).toBe(true);
    expect(g.nodes[g.focus].id).toBe("daily");
  });
  it("calcule les sauts et l'état des arêtes", () => {
    const hops = hopsFrom(g, g.focus);
    expect(hops[g.focus]).toBe(0);
    for (const n of g.nodes[g.focus].neighbors) expect(hops[n]).toBe(1);
    const st = edgeStates(g, hops);
    g.edges.forEach((e, i) => {
      if (e.a === g.focus || e.b === g.focus) expect(st[i]).toBe(2);
    });
  });
  it("choisit les voisins à étiqueter et des pôles fantômes distincts", () => {
    const nb = labelNeighbors(g, g.focus);
    expect(nb.length).toBeLessThanOrEqual(6);
    expect(g.nodes[nb[0]].isHub).toBe(true);
    const gh = ghostHubs(g, g.focus, nb);
    gh.forEach((i) => {
      expect(g.nodes[i].isHub).toBe(true);
      expect(nb).not.toContain(i);
    });
  });
});

describe("étiquettes", () => {
  it("ne se chevauchent pas et restent dans le cadre", () => {
    const labels = Array.from({ length: 6 }, (_, i) => ({ nx: 400 + Math.cos(i) * 20, ny: 300 + Math.sin(i) * 20, w: 90, h: 24 }));
    const bounds = { minX: 16, maxX: 900, minY: 16, maxY: 600 };
    const boxes = placeLabels(labels, 400, 300, { x: 440, y: 250, w: 180, h: 30 }, bounds);
    for (const b of boxes) {
      expect(b.x).toBeGreaterThanOrEqual(16);
      expect(b.x + b.w).toBeLessThanOrEqual(900);
      expect(b.y).toBeGreaterThanOrEqual(16);
    }
    let overlaps = 0;
    for (let i = 0; i < boxes.length; i++)
      for (let j = i + 1; j < boxes.length; j++) {
        const a = boxes[i];
        const b = boxes[j];
        if (a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h) overlaps++;
      }
    expect(overlaps).toBe(0);
  });
  it("trace la courbe d'activité", () => {
    const { line, area } = sparkPaths([0, 1], 100, 20);
    expect(line).toBe("M 0.0 15.0 L 100.0 5.0");
    expect(area.endsWith("L 100 20 L 0 20 Z")).toBe(true);
    expect(sparkPaths([0.5]).line).toBe("");
  });
});

describe("données réelles", () => {
  const job = (id: string, vault: string, pipeline: string, state: Job["state"]) =>
    ({ id, vault, pipeline, state, stage: "apply", source: { name: `${id}.md` }, updated_at: new Date(0).toISOString() }) as unknown as Job;
  it("fait un domaine par coffre, un pôle par pipeline, un satellite par fichier", () => {
    const d = cortexFromVaults(
      [["main", "~/Main", true], ["ulb", "~/ULB", true]],
      [job("a", "main", "cours", "applied"), job("b", "main", "cours", "running"), job("c", "ulb", "notes", "applied")],
      60_000,
    );
    expect(d.demo).toBe(false);
    expect(d.domains.map((x) => x.name)).toEqual(["main", "ulb"]);
    expect(d.domains[0].hubs.map((h) => h.short)).toEqual(["cours"]);
    expect(d.domains[0].hubs[0].edits).toBe("+1 appliqués");
    expect(d.domains[0].satellites).toEqual(["cours/a.md", "cours/b.md"]);
    const g = buildGraph(d);
    expect(g.nodes.length).toBe(2 + 3);
    expect(g.nodes[g.focus].label).toBe("main/cours");
    const j = job("c", "ulb", "notes", "applied");
    expect(g.nodes[nodeForJob(g, j)].label).toBe("notes/c.md");
    expect(nodeForJob(g, job("zz", "main", "autre", "running"))).toBeLessThan(g.nodes.length);
  });
  it("donne un pôle « Inbox » à un coffre vide", () => {
    const d = cortexFromVaults([["main", "~/Main", true]], []);
    expect(d.domains[0].hubs[0].short).toBe("Inbox");
  });
});

describe("activité", () => {
  it("attribue un nœud stable à chaque job", () => {
    expect(jobNode("abc", 50)).toBe(jobNode("abc", 50));
    expect(jobNode("abc", 50)).toBeLessThan(50);
  });
  it("détecte étape franchie, application et échec, pas l'existant", () => {
    const prev = snapshot([
      { id: "a", state: "running", stage: "convert" },
      { id: "b", state: "running", stage: "plan" },
      { id: "c", state: "running", stage: "distill" },
      { id: "d", state: "applied", stage: "garden" },
    ]);
    expect(
      sparks(prev, [
        { id: "a", state: "running", stage: "redact" },
        { id: "b", state: "applied", stage: "garden" },
        { id: "c", state: "failed", stage: "distill" },
        { id: "d", state: "applied", stage: "garden" },
        { id: "e", state: "queued", stage: "detect" },
        { id: "f", state: "applied", stage: "garden" },
      ]),
    ).toEqual([
      { id: "a", kind: "advance" },
      { id: "b", kind: "applied" },
      { id: "c", kind: "failed" },
      { id: "e", kind: "advance" },
    ]);
  });
});

describe("graphe réel des coffres (Option A)", () => {
  it("répartit les dossiers d'un seul coffre sur les deux hémisphères et conserve les vrais wikilinks", () => {
    const nowMs = Date.now();
    const data: CortexGraphData = {
      vaults: [{ id: "main", name: "Main", path: "~/Main", note_count: 3 }],
      nodes: [
        {
          id: "main::01-Cours/Algebre",
          vault: "main",
          path: "01-Cours/Algebre",
          title: "Algèbre linéaire",
          folder: "01-Cours",
          tags: ["math", "cours"],
          excerpt: "Espaces vectoriels et applications linéaires.",
          in_links: 1,
          out_links: 1,
          words: 420,
          updated_at: new Date(nowMs - 3_600_000).toISOString(),
          is_hub: false,
        },
        {
          id: "main::02-Projets/Cortex",
          vault: "main",
          path: "02-Projets/Cortex",
          title: "Architecture Cortex",
          folder: "02-Projets",
          tags: ["architecture"],
          excerpt: "Graphe 3D basé sur les vrais liens.",
          in_links: 1,
          out_links: 1,
          words: 310,
          updated_at: new Date(nowMs - 86_400_000 * 2).toISOString(),
          is_hub: true,
        },
        {
          id: "main::01-Cours/Matrices",
          vault: "main",
          path: "01-Cours/Matrices",
          title: "Matrices",
          folder: "01-Cours",
          tags: ["math"],
          excerpt: "Diagonalisation et valeurs propres.",
          in_links: 0,
          out_links: 1,
          words: 180,
          updated_at: new Date(nowMs - 86_400_000 * 5).toISOString(),
          is_hub: false,
        },
      ],
      edges: [
        { from: "main::01-Cours/Algebre", to: "main::02-Projets/Cortex", kind: "wikilink" },
        { from: "main::01-Cours/Matrices", to: "main::01-Cours/Algebre", kind: "wikilink" },
      ],
      total_notes: 3,
      truncated: false,
      ambiguous_links: 0,
      unresolved_links: 0,
    };
    const g = buildGraphFromReal(data, []);
    // 3 notes réelles (zéro nœud synthétique), dont 2 promues en pôles de dossier
    expect(g.nodes.length).toBe(3);
    const hubs = g.nodes.filter((n) => n.isHub);
    expect(hubs.length).toBe(2);
    // Avec un seul coffre, les deux pôles occupent les deux hémisphères pour garder le cerveau fourni.
    expect(new Set(hubs.map((h) => Math.sign(h.pos.x)))).toEqual(new Set([-1, 1]));
    const algebre = g.nodes.find((n) => n.notePath === "01-Cours/Algebre");
    const cortex = g.nodes.find((n) => n.notePath === "02-Projets/Cortex");
    expect(algebre?.vaultId).toBe("main");
    expect(algebre?.real).toBe(true);
    expect(algebre?.inCount).toBe(1);
    expect(algebre?.outCount).toBe(1);
    expect(algebre?.words).toBe(420);
    const yesterday = new Date(nowMs - 86_400_000).toISOString();
    const activity = cortexActivity(data, algebre!, [
      { vault: "main", updated_at: yesterday },
      { vault: "other", updated_at: new Date(nowMs - 86_400_000 * 3).toISOString() },
    ], nowMs);
    expect(activity[12]).toBeGreaterThan(0.06);
    expect(activity[10]).toBe(0.06);
    expect(algebre!.spark[12]).toBe(0.06);
    // Le vrai wikilink Algèbre <-> Cortex existe dans le graphe.
    expect(algebre!.neighbors.has(cortex!.index)).toBe(true);
  });
});

