// Audit UI Vault Keeper : parcours Playwright headless (aucune fenêtre visible, sélecteurs par rôle/nom/texte).
// Usage : voir README.md. Variables : BASE_URL, PARTS (ex. "1,2,3,4,5,6"), SCREENS (ex. "home,queue"), SCENARIOS (ex. "avalanche"),
// CONCURRENCY (défaut 3), MAX_CLICKS (défaut 70), MAX_SHOTS_CLICK (défaut 10).
import { chromium } from "playwright";
import fs from "node:fs";
import os from "node:os";
import { execFileSync } from "node:child_process";
import path from "node:path";
import { fileURLToPath } from "node:url";

const HERE = path.dirname(fileURLToPath(import.meta.url));
const OUT = process.env.AUDIT_OUT ? path.resolve(process.env.AUDIT_OUT) : path.resolve(HERE, "../../../docs/audits/ui-2026-11");
const SHOTS = path.join(OUT, "screens");
const DATA = path.join(OUT, "data");
fs.mkdirSync(SHOTS, { recursive: true });
fs.mkdirSync(DATA, { recursive: true });

const BASE = process.env.BASE_URL || "http://127.0.0.1:1430";
const PARTS = new Set((process.env.PARTS || "1,2,3,4,5").split(",").map((s) => s.trim()));
const CONC = Number(process.env.CONCURRENCY || 3);
const MAX_CLICKS = Number(process.env.MAX_CLICKS || 70);
const MAX_SHOTS_CLICK = Number(process.env.MAX_SHOTS_CLICK || 10);

const SCREENS = [
  ["home", "Accueil"], ["search", "Rechercher"], ["drop", "Déposer"], ["review", "À réviser"],
  ["queue", "En cours"], ["history", "Historique"], ["watch", "Sources"], ["routing", "Aiguillage"],
  ["models", "Modèles"], ["vaults", "Coffres"], ["settings", "Réglages"], ["machine", "Machine"],
  ["audit", "Sécurité"], ["onboarding", "Configuration guidée"],
];
const only = process.env.SCREENS ? new Set(process.env.SCREENS.split(",")) : null;
const SCREEN_LIST = SCREENS.filter(([id]) => !only || only.has(id));
const SIZES = [[1440, 900], [1024, 700]];
// Scénarios limites de la partie 4 ; SCENARIOS="avalanche" pour n'en relancer qu'un (sans l'onboarding).
const SCENARIOS = process.env.SCENARIOS ? process.env.SCENARIOS.split(",").map((s) => s.trim()) : ["empty", "long", "many", "errors", "avalanche"];
const CWEBP = process.env.CWEBP || (fs.existsSync("/opt/homebrew/bin/cwebp") ? "/opt/homebrew/bin/cwebp" : "cwebp");
const WEBP_Q = process.env.WEBP_Q || "82";

// ---------- état global du journal ----------
const JSON_PATH = path.join(DATA, "parcours.json");
let R = { meta: {}, ecrans: {}, clavier: null, onboarding: null, mesures: {}, reseau_externe: [], captures: [] };
if (fs.existsSync(JSON_PATH) && process.env.FRESH !== "1") {
  try { R = JSON.parse(fs.readFileSync(JSON_PATH, "utf8")); } catch { /* repart de zéro */ }
}
R.meta = { date: new Date().toISOString(), base: BASE, playwright: "1.65.x", navigateur: "chromium headless", parties: [...PARTS] };
const externes = new Set(R.reseau_externe || []);
const shotSet = new Set(R.captures || []);
const save = () => {
  R.reseau_externe = [...externes];
  R.captures = [...shotSet].sort();
  fs.writeFileSync(JSON_PATH, JSON.stringify(R, null, 1));
};
const E = (id) => (R.ecrans[id] ??= { label: SCREENS.find((s) => s[0] === id)?.[1] ?? id, normal: {}, scenarios: {}, clics: null, console: [], mesures: {} });

const log = (...a) => console.log(new Date().toISOString().slice(11, 19), ...a);
const slug = (s) => (s || "sans-nom").normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-+|-+$/g, "").slice(0, 40) || "sans-nom";
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
let CUR_SCREEN = "";
const url = (scenario = "normal", extra = "", screen = "") => `${BASE}/?scenario=${scenario}${extra}${screen ? "&__s=" + encodeURIComponent(screen) : ""}`;

// ---------- session (contexte + page + collecte console/réseau) ----------
async function newSession(browser, { w = 1440, h = 900, reduced = true, screen = "home", scenario = "normal", extra = "", dsf = 1 } = {}) {
  const ctx = await browser.newContext({ viewport: { width: w, height: h }, deviceScaleFactor: dsf, reducedMotion: reduced ? "reduce" : "no-preference", locale: "fr-FR", colorScheme: "dark" });
  await ctx.addInitScript(() => { try { const s = new URLSearchParams(location.search).get("__s"); if (s) localStorage.setItem("vk.screen", JSON.stringify(s)); } catch { /* */ } });
  await ctx.route("**/*", (route) => {
    const u = route.request().url();
    if (/^(data|blob|about|chrome):/.test(u)) return route.continue();
    try {
      const h2 = new URL(u).hostname;
      if (h2 === "127.0.0.1" || h2 === "localhost") return route.continue();
      externes.add(new URL(u).host);
      return route.abort();
    } catch { return route.continue(); }
  });
  const page = await ctx.newPage();
  const S = { ctx, page, bucket: null, scenario, extra };
  S.setBucket = (b) => { S.bucket = b; };
  const push = (o) => { if (S.bucket) S.bucket.push(o); };
  page.on("console", (m) => {
    const t = m.type();
    if (t === "error" || t === "warning") push({ type: t, text: m.text().slice(0, 300), src: m.location()?.url?.replace(BASE, "") ?? "" });
  });
  page.on("pageerror", (e) => push({ type: "pageerror", text: String(e.message || e).slice(0, 300) }));
  page.on("requestfailed", (r) => { if (/ERR_ABORTED/.test(r.failure()?.errorText ?? "")) return; if (!/^(data|blob)/.test(r.url())) push({ type: "requestfailed", text: `${r.method()} ${r.url().slice(0, 120)} ${r.failure()?.errorText ?? ""}` }); });
  page.on("response", (r) => { if (r.status() >= 400) push({ type: "http" + r.status(), text: r.url().slice(0, 140) }); });
  S.close = () => ctx.close().catch(() => {});
  return S;
}

async function ready(page, extraMs = 300, home = false) {
  await page.waitForSelector(".splash", { state: "detached", timeout: 12000 }).catch(() => {});
  await page.waitForFunction(() => { const t = document.querySelector(".top-stats")?.textContent ?? ""; return !t.includes("…") || !document.querySelector(".top-stats"); }, null, { timeout: 4000 }).catch(() => {});
  if (home) await page.waitForSelector(".cx, .cx-empty", { timeout: 5000 }).catch(() => {});
  await sleep(home ? Math.max(extraMs, 900) : extraMs);
}
async function load(S, screen, scenario = S.scenario, extra = S.extra, opts = {}) {
  await S.page.goto(url(scenario, extra, screen), { waitUntil: "load", timeout: 20000 });
  await ready(S.page, opts.settle ?? 300, screen === "home");
}

async function shot(S, name, opts = {}) {
  // Capture PNG dans un fichier temporaire, puis conversion en .webp (cwebp -q 82) dans screens/.
  const file = `${name}.webp`;
  const tmp = path.join(os.tmpdir(), `vk-audit-${process.pid}-${Math.random().toString(36).slice(2)}.png`);
  try {
    await S.page.screenshot({ path: tmp, fullPage: !!opts.full, timeout: 8000, ...(opts.clip ? { clip: opts.clip } : {}) });
    execFileSync(CWEBP, ["-quiet", "-q", WEBP_Q, tmp, "-o", path.join(SHOTS, file)]);
    shotSet.add(file);
    return file;
  } catch (e) { return null; } finally { fs.rmSync(tmp, { force: true }); }
}

// ---------- fonctions exécutées dans la page ----------
const IN_PAGE = {
  enumerate: () => {
    const sel = 'button, a[href], [role=button], [role=link], [role=tab], [role=menuitem], [role=checkbox], [role=switch], [role=radio], [role=option], summary, [onclick], input[type=checkbox], input[type=radio]';
    const out = [];
    document.querySelectorAll("[data-audit-idx]").forEach((e) => e.removeAttribute("data-audit-idx"));
    const els = [...document.querySelectorAll(sel)];
    els.forEach((el, i) => {
      const r = el.getBoundingClientRect();
      const cs = getComputedStyle(el);
      if (r.width < 1 || r.height < 1 || cs.visibility === "hidden" || cs.display === "none" || Number(cs.opacity) < 0.02) return;
      if (el.closest('[aria-hidden="true"]') || el.closest(".splash")) return;
      if (el.closest("[inert]")) return;
      const tag = el.tagName.toLowerCase();
      const type = el.getAttribute("type");
      let role = el.getAttribute("role") || (tag === "a" ? "link" : tag === "button" ? "button" : tag === "summary" ? "button" : tag === "input" ? type : "clickable");
      const txt = (el.innerText || "").replace(/\s+/g, " ").trim();
      const lab = el.getAttribute("aria-label");
      let name = lab || txt || el.getAttribute("title") || el.querySelector("img")?.alt || el.value || "";
      if (!name && el.id) name = document.querySelector(`label[for="${el.id}"]`)?.innerText ?? "";
      if (!name && tag === "input") name = el.closest("label")?.innerText?.replace(/\s+/g, " ").trim() ?? "";
      const zone = el.closest('nav[aria-label="Écrans"]') ? "nav" : el.closest("header.topbar") ? "topbar" : el.closest(".ticker") ? "ticker" : "contenu";
      el.setAttribute("data-audit-idx", String(i));
      out.push({ i, tag, role, name: name.slice(0, 80), title: el.getAttribute("title") || "", cls: (el.className && el.className.baseVal === undefined ? String(el.className) : "").split(" ")[0] || "", disabled: !!(el.disabled || el.getAttribute("aria-disabled") === "true"), zone, hasName: !!name, x: Math.round(r.x), y: Math.round(r.y), w: Math.round(r.width), h: Math.round(r.height) });
    });
    return out;
  },
  textLines: () => {
    const skip = ".ticker, .toasts, .splash, .top-stats";
    const lines = [];
    const w = document.createTreeWalker(document.getElementById("root") || document.body, NodeFilter.SHOW_TEXT);
    let n;
    while ((n = w.nextNode())) {
      const t = n.textContent.replace(/\s+/g, " ").trim();
      if (!t) continue;
      if (n.parentElement?.closest(skip)) continue;
      lines.push(t);
    }
    return lines;
  },
  state: () => {
    const sels = ['[role=dialog]', '[role=alertdialog]', '[role=menu]', '[role=listbox]', '.palette', '.cx-inspector:not([aria-hidden="true"])', '.vx-add', '.vx-lint', '.wiz', '.diff', '.dp-banner'];
    const ov = {};
    for (const s of sels) { const n = [...document.querySelectorAll(s)].filter((e) => e.getBoundingClientRect().width > 0).length; if (n) ov[s] = n; }
    const cur = document.querySelector('nav[aria-label="Écrans"] [aria-current="page"]');
    const toasts = [...document.querySelectorAll(".toasts > *")].map((e) => e.innerText.replace(/\s+/g, " ").trim()).filter(Boolean);
    const a = document.activeElement;
    return {
      ov, toasts,
      screen: cur ? cur.innerText.replace(/\s+/g, " ").trim() : "",
      h1: document.querySelector("h1")?.innerText?.trim() ?? "",
      tab: document.querySelector('[role=tab][aria-selected="true"]')?.innerText?.trim() ?? "",
      nodes: document.querySelectorAll("*").length,
      focus: a && a !== document.body ? `${a.tagName.toLowerCase()}${a.getAttribute("aria-label") ? `[${a.getAttribute("aria-label")}]` : ""}:${(a.innerText || a.value || "").slice(0, 40)}` : "",
      url: location.search,
    };
  },
  ctl: (idx) => {
    const el = document.querySelector(`[data-audit-idx="${idx}"]`);
    if (!el) return null;
    return ["aria-pressed", "aria-checked", "aria-expanded", "aria-selected", "class", "disabled"].map((a) => `${a}=${el.getAttribute(a)}`).join("|") + "|txt=" + (el.innerText || "").slice(0, 40);
  },
  overflow: () => {
    const res = [];
    const seen = new Set();
    const vw = window.innerWidth;
    const sel = (el) => { let s = el.tagName.toLowerCase(); if (el.id) s += "#" + el.id; const c = typeof el.className === "string" ? el.className.trim().split(/\s+/).slice(0, 2).join(".") : ""; if (c) s += "." + c; return s; };
    for (const el of document.querySelectorAll("body *")) {
      const r = el.getBoundingClientRect();
      if (r.width < 1 || r.height < 1) continue;
      const cs = getComputedStyle(el);
      if (cs.visibility === "hidden" || cs.display === "none") continue;
      if (el.closest(".splash, canvas, svg, .cx, .ticker, [aria-hidden='true']") || el.classList.contains("sr-only")) continue;
      let kind = null;
      if (el.scrollWidth > el.clientWidth + 1 && el.clientWidth > 0) {
        if (cs.overflowX === "visible" && cs.display !== "inline" && !["svg", "canvas"].includes(el.tagName.toLowerCase())) kind = "debordement-visible";
        else if (cs.textOverflow === "ellipsis" && cs.overflowX !== "visible") kind = "tronque-ellipsis";
        else if (cs.overflowX === "hidden" || cs.overflowX === "clip") kind = "coupe-hidden";
      }
      if (!kind && r.right > vw + 1 && !el.closest("[style*='translate']")) kind = "hors-viewport-droite";
      if (!kind) continue;
      const key = kind + sel(el);
      if (seen.has(key)) continue;
      seen.add(key);
      res.push({ kind, el: sel(el), texte: (el.innerText || "").replace(/\s+/g, " ").trim().slice(0, 60), scrollW: el.scrollWidth, clientW: el.clientWidth, droite: Math.round(r.right) });
      if (res.length >= 25) break;
    }
    const doc = document.documentElement;
    return { pageScrollX: doc.scrollWidth > window.innerWidth + 1, docScrollW: doc.scrollWidth, innerW: window.innerWidth, items: res };
  },
};

const agg = (arr) => {
  const m = new Map();
  for (const c of arr) { const k = `${c.type}|${c.text}`; m.set(k, (m.get(k) ?? { ...c, n: 0 })); m.get(k).n++; }
  return [...m.values()];
};
const diffLines = (a, b, noise) => {
  const cnt = (l) => l.reduce((m, x) => (m.set(x, (m.get(x) ?? 0) + 1), m), new Map());
  const A = cnt(a), B = cnt(b);
  const added = [], removed = [];
  for (const [k, n] of B) if ((A.get(k) ?? 0) < n && !noise.has(k)) added.push(k);
  for (const [k, n] of A) if ((B.get(k) ?? 0) < n && !noise.has(k)) removed.push(k);
  return { added, removed };
};
const ovOpened = (b, a) => Object.keys(a).filter((k) => (a[k] ?? 0) > (b[k] ?? 0));

// ---------- PARTIE 1 : captures plein écran normal, 2 tailles ----------
async function part1(browser) {
  log("Partie 1 : captures normal x 2 tailles");
  for (const [w, h] of SIZES) {
    const S = await newSession(browser, { w, h, reduced: false });
    for (const [id] of SCREEN_LIST) {
      try {
        const bucket = [];
        S.setBucket(bucket);
        await load(S, id, "normal", "", { settle: 500 });
        if (id === "home") await sleep(1500);
        const f = await shot(S, `${id}__normal__${w}x${h}`);
        const st = await S.page.evaluate(IN_PAGE.state);
        const ov = await S.page.evaluate(IN_PAGE.overflow);
        const e = E(id);
        e.normal[`${w}x${h}`] = { capture: f, nodes: st.nodes, h1: st.h1, debordements: ov, console: agg(bucket) };
        e.console.push(...agg(bucket).map((c) => ({ ...c, ctx: `normal ${w}x${h}` })));
      } catch (err) { log("p1 échec", id, w, err.message.split("\n")[0]); E(id).normal[`${w}x${h}`] = { erreur: err.message.split("\n")[0] }; }
    }
    await S.close();
    save();
  }
}

// ---------- PARTIE 2 : clic sur chaque élément ----------
async function auditScreen(browser, id) {
  const S = await newSession(browser, { reduced: true });
  const e = E(id);
  const bucket = [];
  S.setBucket(bucket);
  const rec = { total_enumeres: 0, cliques: 0, ignores_doublons: 0, sans_nom: [], desactives: [], elements: [] };
  try {
    await load(S, id, "normal", "", { settle: 400 });
    const all = await S.page.evaluate(IN_PAGE.enumerate);
    rec.total_enumeres = all.length;
    // bruit : deux instantanés à 450 ms d'intervalle
    const l0 = await S.page.evaluate(IN_PAGE.textLines);
    await sleep(450);
    const l1 = await S.page.evaluate(IN_PAGE.textLines);
    const noise = new Set(diffLines(l0, l1, new Set()).added.concat(diffLines(l0, l1, new Set()).removed));
    rec.bruit_lignes = noise.size;

    const perKey = new Map();
    const todo = [];
    for (const el of all) {
      if (!el.hasName) rec.sans_nom.push({ tag: el.tag, role: el.role, cls: el.cls, titre: el.title, zone: el.zone });
      if (el.disabled) { rec.desactives.push(el.name || "(sans nom)"); continue; }
      if (id !== "home" && (el.zone === "nav" || el.zone === "topbar" || el.zone === "ticker")) continue;
      if (el.zone === "ticker") continue;
      const nm = /\.(pdf|md|png|html|docx|txt|jpg)\b|\d/.test(el.name) || el.name.length > 28 ? "" : el.name;
      const key = `${el.zone}|${el.tag}.${el.cls}|${el.role}|${nm}`;
      const n = (perKey.get(key) ?? 0) + 1;
      perKey.set(key, n);
      if (n > 3) { rec.ignores_doublons++; continue; }
      todo.push(el);
    }
    let shots = 0;
    const slugs = new Map();
    for (const el of todo.slice(0, MAX_CLICKS)) {
      const item = { libelle: el.name || "(sans nom)", role: el.role, zone: el.zone, classe: el.cls, effet: [], erreurs_console: [] };
      const b = [];
      try {
        S.setBucket(b);
        await load(S, id, "normal", "", { settle: 250 });
        const cur = await S.page.evaluate(IN_PAGE.enumerate);
        // retrouve l'élément par (zone, tag, cls, role, nom) puis ordre
        let match = cur.find((c) => c.zone === el.zone && c.tag === el.tag && c.cls === el.cls && c.name === el.name && c.role === el.role && !c.disabled);
        if (!match) { item.effet = ["introuvable après rechargement"]; item.erreurs_console = []; rec.elements.push(item); continue; }
        const before = await S.page.evaluate(IN_PAGE.state);
        const lb = await S.page.evaluate(IN_PAGE.textLines);
        const ctlB = await S.page.evaluate(IN_PAGE.ctl, match.i);
        const loc = S.page.locator(`[data-audit-idx="${match.i}"]`).first();
        try {
          await loc.click({ timeout: 2500 });
        } catch (ce) {
          item.effet = [`clic impossible : ${ce.message.split("\n")[0].slice(0, 140)}`];
          // tente un clic forcé pour voir si l'effet existe malgré tout
          item.clic_force = true;
          await loc.click({ timeout: 1500, force: true }).catch(() => {});
        }
        item.clic = true;
        await sleep(400);
        const after = await S.page.evaluate(IN_PAGE.state);
        const la = await S.page.evaluate(IN_PAGE.textLines);
        const ctlA = await S.page.evaluate(IN_PAGE.ctl, match.i);
        const eff = [];
        if (after.screen !== before.screen || after.h1 !== before.h1 || after.tab !== before.tab) eff.push(`écran/onglet changé : « ${before.screen || before.h1} ${before.tab} » -> « ${after.screen || after.h1} ${after.tab} »`);
        const opened = ovOpened(before.ov, after.ov);
        if (opened.length) eff.push(`overlay ouvert : ${opened.join(", ")}`);
        const newToast = after.toasts.filter((t) => !before.toasts.includes(t));
        if (newToast.length) eff.push(`toast : ${newToast.join(" / ").slice(0, 120)}`);
        if (ctlB !== null && ctlA !== null && ctlB !== ctlA) eff.push("état du contrôle modifié (aria/classe/texte)");
        const d = diffLines(lb, la, noise);
        if (d.added.length || d.removed.length) item.diff_texte = { ajoutes: d.added.slice(0, 6), retires: d.removed.slice(0, 6), n_ajoutes: d.added.length, n_retires: d.removed.length };
        if ((d.added.length || d.removed.length) && !eff.some((x) => x.startsWith("écran"))) eff.push(`texte modifié (+${d.added.length}/-${d.removed.length})`);
        const dn = after.nodes - before.nodes;
        if (Math.abs(dn) >= 8 && !eff.some((x) => x.startsWith("écran") || x.startsWith("texte"))) eff.push(`structure DOM modifiée (${dn > 0 ? "+" : ""}${dn} nœuds)`);
        if (after.focus && after.focus !== before.focus && !eff.length) eff.push(`focus déplacé vers ${after.focus}`);
        if (after.url !== before.url) eff.push("URL modifiée");
        const keep = item.effet.filter((x) => x.startsWith("clic impossible"));
        item.effet = [...keep, ...eff];
        item.rien = eff.length === 0;
        item.nodes_delta = dn;
        const strong = eff.length > 0;
        if (strong && shots < MAX_SHOTS_CLICK) {
          const sl = slug(item.libelle) || "sans-nom";
          const c = (slugs.get(sl) ?? 0) + 1; slugs.set(sl, c);
          item.capture = await shot(S, `${id}__clic-${sl}${c > 1 ? "-" + c : ""}`);
          shots++;
        }
        // Échap si overlay
        if (opened.length) {
          await S.page.keyboard.press("Escape");
          await sleep(300);
          const esc = await S.page.evaluate(IN_PAGE.state);
          const still = opened.filter((k) => (esc.ov[k] ?? 0) > (before.ov[k] ?? 0));
          item.escape_ferme = still.length === 0;
          if (still.length) item.escape_reste = still;
        }
        // alertdialog : clic sur « Confirmer »
        if (opened.includes("[role=alertdialog]")) {
          const loadedAgain = true;
          await load(S, id, "normal", "", { settle: 250 });
          const cur2 = await S.page.evaluate(IN_PAGE.enumerate);
          const m2 = cur2.find((c) => c.zone === el.zone && c.tag === el.tag && c.cls === el.cls && c.name === el.name && c.role === el.role);
          if (m2 && loadedAgain) {
            await S.page.locator(`[data-audit-idx="${m2.i}"]`).first().click({ timeout: 2000 }).catch(() => {});
            await sleep(300);
            const lb2 = await S.page.evaluate(IN_PAGE.textLines);
            const conf = S.page.locator('[role=alertdialog]').getByRole("button", { name: /Confirmer/ }).first();
            if (await conf.count()) {
              await conf.click({ timeout: 2000 }).catch(() => {});
              await sleep(400);
              const la2 = await S.page.evaluate(IN_PAGE.textLines);
              const st2 = await S.page.evaluate(IN_PAGE.state);
              const d2 = diffLines(lb2, la2, noise);
              item.confirmation = { toasts: st2.toasts.slice(0, 3), texte_ajoute: d2.added.slice(0, 4), texte_retire: d2.removed.slice(0, 3) };
            }
          }
        }
      } catch (err) {
        item.effet = [...item.effet, `échec : ${err.message.split("\n")[0].slice(0, 140)}`];
      }
      item.erreurs_console = agg(b);
      rec.elements.push(item);
      rec.cliques++;
    }
    rec.non_cliques_cap = Math.max(0, todo.length - MAX_CLICKS);
  } catch (err) {
    rec.erreur = err.message.split("\n")[0];
  }
  e.clics = rec;
  e.console.push(...agg(bucket).map((c) => ({ ...c, ctx: "chargement (parcours)" })));
  for (const it of rec.elements) for (const c of it.erreurs_console) e.console.push({ ...c, ctx: `clic « ${it.libelle} »` });
  await S.close();
  log("Partie 2 :", id, `${rec.cliques}/${rec.total_enumeres} cliqués`);
}
async function part2(browser) {
  log("Partie 2 : clics par élément (concurrence", CONC + ")");
  const q = [...SCREEN_LIST.map((s) => s[0])];
  await Promise.all(Array.from({ length: CONC }, async () => {
    while (q.length) { const id = q.shift(); try { await auditScreen(browser, id); } catch (err) { log("p2 échec", id, err.message); } save(); }
  }));
}

// ---------- PARTIE 3 : clavier ----------
async function part3(browser) {
  log("Partie 3 : clavier");
  const S = await newSession(browser, { reduced: false });
  const bucket = [];
  S.setBucket(bucket);
  const K = { tab_order: [], palette: {}, raccourcis: {}, console: [] };
  try {
    await load(S, "home", "normal", "", { settle: 800 });
    await sleep(1200);
    const p = S.page;
    await p.evaluate(() => { document.activeElement?.blur?.(); window.scrollTo(0, 0); });
    const shotAt = new Set([1, 4, 8, 12, 18, 25]);
    for (let i = 1; i <= 25; i++) {
      await p.keyboard.press("Tab");
      await sleep(80);
      const info = await p.evaluate(() => {
        const a = document.activeElement;
        if (!a || a === document.body) return { vide: true };
        const cs = getComputedStyle(a);
        const r = a.getBoundingClientRect();
        const fv = (() => { try { return a.matches(":focus-visible"); } catch { return null; } })();
        return {
          tag: a.tagName.toLowerCase(), role: a.getAttribute("role") || "", aria: a.getAttribute("aria-label") || "", classe: String(a.className?.baseVal ?? a.className).split(" ")[0],
          texte: (a.innerText || a.value || "").replace(/\s+/g, " ").trim().slice(0, 50), titre: a.getAttribute("title") || "",
          outline: `${cs.outlineStyle} ${cs.outlineWidth} ${cs.outlineColor}`, boxShadow: cs.boxShadow === "none" ? "none" : cs.boxShadow.slice(0, 80),
          focusVisible: fv,
          indicateur: (cs.outlineStyle !== "none" && parseFloat(cs.outlineWidth) > 0) || cs.boxShadow !== "none",
          dansViewport: r.top >= 0 && r.bottom <= innerHeight && r.left >= 0 && r.right <= innerWidth, zone: a.closest('nav[aria-label="Écrans"]') ? "nav" : a.closest("header.topbar") ? "topbar" : a.closest("aside") ? "aside" : "contenu",
        };
      });
      K.tab_order.push({ n: i, ...info });
      if (shotAt.has(i)) K.tab_order[K.tab_order.length - 1].capture = await shot(S, `clavier__tab-${String(i).padStart(2, "0")}`);
    }
    K.tab_sans_indicateur = K.tab_order.filter((t) => !t.vide && !t.indicateur).map((t) => `${t.n}: ${t.tag} ${t.aria || t.texte}`);

    // palette ⌘K
    await load(S, "home", "normal", "", { settle: 600 });
    const st = async () => p.evaluate(IN_PAGE.state);
    await p.keyboard.press("Meta+k"); await sleep(400);
    let s1 = await st();
    K.palette.ouverture = { overlay: s1.ov, focus: s1.focus };
    K.palette.capture_ouverte = await shot(S, "clavier__palette-ouverte");
    await p.keyboard.type("cours", { delay: 40 }); await sleep(300);
    K.palette.options_apres_cours = await p.locator('[role=option]').allInnerTexts().catch(() => []);
    K.palette.capture_cours = await shot(S, "clavier__palette-cours");
    await p.keyboard.press("ArrowDown"); await sleep(150);
    K.palette.option_active_apres_fleche = await p.evaluate(() => { const o = [...document.querySelectorAll("[role=option]")]; const a = o.find((x) => x.getAttribute("aria-selected") === "true" || x.classList.contains("on") || x.classList.contains("sel") || x.classList.contains("active")); return a ? a.innerText.replace(/\s+/g, " ") : null; });
    K.palette.capture_fleche = await shot(S, "clavier__palette-fleche");
    await p.keyboard.press("Enter"); await sleep(600);
    const s2 = await st();
    K.palette.apres_entree = { ecran: s2.screen, h1: s2.h1, overlay: s2.ov, toasts: s2.toasts };
    K.palette.capture_entree = await shot(S, "clavier__palette-entree");
    // Échap
    await p.keyboard.press("Meta+k"); await sleep(300);
    await p.keyboard.press("Escape"); await sleep(300);
    const s3 = await st();
    K.palette.echap_ferme = !s3.ov[".palette"] && !s3.ov["[role=dialog]"];
    // aucun résultat
    await p.keyboard.press("Meta+k"); await sleep(250);
    await p.keyboard.type("zzzzqq"); await sleep(250);
    K.palette.capture_aucun_resultat = await shot(S, "clavier__palette-aucun-resultat");
    await p.keyboard.press("Escape"); await sleep(250);
    // Ctrl+K (hors macOS)
    await p.keyboard.press("Control+k"); await sleep(300);
    K.palette.ctrl_k_ouvre = !!(await st()).ov[".palette"] || !!(await st()).ov["[role=dialog]"];
    await p.keyboard.press("Escape"); await sleep(250);
    // clic hors palette
    await p.keyboard.press("Meta+k"); await sleep(300);
    await p.mouse.click(5, 5); await sleep(300);
    K.palette.clic_fond_ferme = !(await st()).ov[".palette"];
    if ((await st()).ov[".palette"]) await p.keyboard.press("Escape");

    // ⌘⇧P
    const pauseLabel = () => p.evaluate(() => [...document.querySelectorAll("header.topbar button")].map((b) => b.innerText.trim()).filter((t) => /Pause|Reprendre/.test(t)).join("|"));
    const b0 = await pauseLabel();
    await p.keyboard.press("Meta+Shift+P"); await sleep(500);
    const b1 = await pauseLabel();
    K.raccourcis["Meta+Shift+P"] = { avant: b0, apres: b1, toasts: (await st()).toasts };
    K.raccourcis.capture_pause = await shot(S, "clavier__pause-globale");
    await p.keyboard.press("Meta+Shift+P"); await sleep(400);
    K.raccourcis["Meta+Shift+P (2e)"] = { apres: await pauseLabel() };

    // ⌘0..9 et ⌘F
    const ids = { 0: "home", 1: "drop", 2: "review", 3: "queue", 4: "history", 5: "watch", 6: "routing", 7: "models", 8: "vaults", 9: "settings", f: "search" };
    K.raccourcis.ecrans = {};
    for (const k of ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "f"]) {
      await p.keyboard.press(`Meta+${k}`); await sleep(450);
      const s = await st();
      K.raccourcis.ecrans["Meta+" + k] = { attendu: ids[k], ecran: s.screen || "(aucun actif)", h1: s.h1, erreur: false };
    }
    K.raccourcis.capture_dernier = await shot(S, "clavier__cmd-f-recherche");
    // ⌘B
    await load(S, "home", "normal", "", { settle: 500 });
    const w0 = await p.evaluate(() => document.querySelector('nav[aria-label="Écrans"]')?.getBoundingClientRect().width ?? 0);
    await p.keyboard.press("Meta+b"); await sleep(500);
    const w1 = await p.evaluate(() => document.querySelector('nav[aria-label="Écrans"]')?.getBoundingClientRect().width ?? 0);
    K.raccourcis["Meta+B"] = { largeur_nav_avant: Math.round(w0), apres: Math.round(w1), capture: await shot(S, "clavier__barre-laterale-reduite") };
    await p.keyboard.press("Meta+b"); await sleep(400);
    K.raccourcis["Meta+B (2e)"] = { largeur_nav: Math.round(await p.evaluate(() => document.querySelector('nav[aria-label="Écrans"]')?.getBoundingClientRect().width ?? 0)) };
    await p.keyboard.press("Meta+\\"); await sleep(400);
    K.raccourcis["Meta+\\"] = { largeur_nav: Math.round(await p.evaluate(() => document.querySelector('nav[aria-label="Écrans"]')?.getBoundingClientRect().width ?? 0)) };

    // Cortex : touche I puis Échap
    await load(S, "home", "normal", "", { settle: 800 });
    await p.locator(".cx").first().focus({ timeout: 2000 }).catch(() => {});
    await p.keyboard.press("i"); await sleep(500);
    const si = await st();
    K.cortex = { inspecteur_ouvert_par_I: !!si.ov[".cx-inspector:not([aria-hidden=\"true\"])"], capture: await shot(S, "clavier__cortex-inspecteur") };
    await p.keyboard.press("Escape"); await sleep(400);
    K.cortex.echap_ferme = !(await st()).ov[".cx-inspector:not([aria-hidden=\"true\"])"];
  } catch (err) { K.erreur = err.message.split("\n")[0]; log("p3 erreur", K.erreur); }
  K.console = agg(bucket);
  R.clavier = K;
  await S.close();
  save();
}

// ---------- PARTIE 4 : scénarios limites + onboarding ----------
async function part4(browser) {
  log("Partie 4 : scénarios limites");
  const q = [];
  for (const sc of SCENARIOS) for (const [id] of SCREEN_LIST) q.push([sc, id]);
  const byScen = {};
  for (const sc of SCENARIOS) byScen[sc] = SCREEN_LIST.map((s) => s[0]);
  await Promise.all(SCENARIOS.map(async (sc) => {
    const S = await newSession(browser, { reduced: true, scenario: sc });
    for (const id of byScen[sc]) {
      const bucket = [];
      try {
        S.setBucket(bucket);
        await load(S, id, sc, "", { settle: 600 });
        if (id === "home") await sleep(1000);
        const f = await shot(S, `${id}__${sc}__1440x900`);
        const st = await S.page.evaluate(IN_PAGE.state);
        const ov = await S.page.evaluate(IN_PAGE.overflow);
        const toast = st.toasts;
        E(id).scenarios[sc] = { capture: f, nodes: st.nodes, h1: st.h1, toasts: toast, debordements: ov, console: agg(bucket) };
        E(id).console.push(...agg(bucket).map((c) => ({ ...c, ctx: `scénario ${sc}` })));
      } catch (err) { E(id).scenarios[sc] = { erreur: err.message.split("\n")[0] }; }
    }
    await S.close();
    save();
  }));

  if (process.env.SCENARIOS) { log("SCENARIOS défini : onboarding non relancé"); return; }
  // onboarding : zéro coffre
  log("Partie 4b : onboarding (vaults=0)");
  const S = await newSession(browser, { reduced: true, screen: null, scenario: "empty", extra: "&vaults=0" });
  const bucket = [];
  S.setBucket(bucket);
  const O = { etapes: [], console: [] };
  try {
    await S.page.goto(url("empty", "&vaults=0"), { waitUntil: "load" });
    await ready(S.page, 800);
    const p = S.page;
    for (let n = 1; n <= 24; n++) {
      const info = await p.evaluate(() => ({
        h1: document.querySelector("h1")?.innerText?.trim() ?? "", eyebrow: document.querySelector(".onb-eyebrow, .eyebrow")?.innerText?.trim() ?? "",
        titre: document.querySelector("[id^=q-]")?.innerText?.trim() ?? "", options: [...document.querySelectorAll(".onb-opt")].map((o) => o.innerText.replace(/\s+/g, " ").trim()).slice(0, 8),
        boutons: [...document.querySelectorAll("button")].filter((b) => b.getBoundingClientRect().width > 0).map((b) => b.innerText.replace(/\s+/g, " ").trim()).slice(0, 8),
        finale: /C'est prêt/.test(document.body.innerText),
      }));
      const f = await shot(S, `onboarding__etape-${String(n).padStart(2, "0")}`);
      O.etapes.push({ n, capture: f, ...info });
      if (info.finale) break;
      // répondre
      const opt = p.locator("label.onb-opt").first();
      if (await opt.count()) await opt.click({ timeout: 2000 }).catch(() => {});
      else {
        const fld = p.locator("input.onb-input, textarea.onb-input").first();
        if (await fld.count()) {
          const kind = await fld.getAttribute("placeholder");
          await fld.fill(/Obsidian/.test(kind || "") ? "~/Obsidian/AuditTest" : kind === "0" ? "5" : "Test d'audit").catch(() => {});
        }
      }
      await sleep(200);
      const next = p.locator("button.btn-primary").first();
      if (!(await next.count())) { O.etapes[O.etapes.length - 1].blocage = "pas de bouton principal"; break; }
      const dis = await next.isDisabled();
      if (dis) { O.etapes[O.etapes.length - 1].blocage = "bouton principal désactivé"; break; }
      await next.click({ timeout: 2000 }).catch(() => {});
      await sleep(600);
    }
    // retour arrière depuis l'étape courante
    const back = p.getByRole("button", { name: /Retour/ }).first();
    O.retour_present_en_fin = (await back.count()) > 0;
  } catch (err) { O.erreur = err.message.split("\n")[0]; }
  O.console = agg(bucket);
  R.onboarding = O;
  await S.close();
  save();
}

// ---------- PARTIE 6 : scénario avalanche (Accueil saturé d'échecs) ----------
async function part6(browser) {
  log("Partie 6 : avalanche (Accueil)");
  const A = (R.avalanche = { scenario: "avalanche", captures: [], accueil: {}, interactions: {} });
  const grab = IN_PAGE_AVALANCHE;
  // 1024x700 : Accueil
  {
    const S = await newSession(browser, { reduced: true, w: 1024, h: 700, scenario: "avalanche" });
    const bucket = []; S.setBucket(bucket);
    await load(S, "home", "avalanche", "", { settle: 600 }); await sleep(1500);
    A.captures.push(await shot(S, "home__avalanche__1024x700"));
    A.accueil["1024x700"] = await S.page.evaluate(grab);
    E("home").scenarios.avalanche_1024 = { capture: "home__avalanche__1024x700.webp", console: agg(bucket) };
    await S.close();
  }
  // 1440x900 : fil Activité, ligne d'échec, barre du bas (zoom x2), Reprendre, « N en échec »
  const S = await newSession(browser, { reduced: true, w: 1440, h: 900, scenario: "avalanche", dsf: 2 });
  const bucket = []; S.setBucket(bucket);
  const p = S.page;
  await load(S, "home", "avalanche", "", { settle: 600 }); await sleep(5000); // laisse 2 ticks (~2,2 s) émettre des échecs
  A.accueil["1440x900"] = await p.evaluate(grab);
  A.captures.push(await shot(S, "home__avalanche__1440x900-2x"));
  const feed = await p.locator(".hm-feed").first().boundingBox();
  if (feed) A.captures.push(await shot(S, "home__avalanche__fil-activite", { clip: { x: Math.max(0, feed.x - 8), y: Math.max(0, feed.y - 8), width: feed.width + 16, height: feed.height + 16 } }));
  const tk = await p.locator(".ticker").first().boundingBox();
  if (tk) A.captures.push(await shot(S, "home__avalanche__barre-du-bas", { clip: { x: 0, y: Math.max(0, tk.y - 6), width: tk.width, height: tk.height + 12 } }));
  // clic sur une ligne d'échec du fil
  try {
    const row = p.locator(".hm-node.t-bad .hm-node-btn, .hm-node.t-err .hm-node-btn, .hm-node.t-fail .hm-node-btn, .hm-node-btn").first();
    const lib = (await row.innerText()).replace(/\s+/g, " ").slice(0, 160);
    await row.click({ timeout: 3000 });
    await sleep(900);
    const st = await p.evaluate(IN_PAGE.state);
    A.interactions.clic_ligne_echec = { ligne: lib, h1: st.h1, toasts: st.toasts, titre_attr: await row.getAttribute("title") };
    A.captures.push(await shot(S, "home__avalanche__clic-ligne-echec"));
  } catch (err) { A.interactions.clic_ligne_echec = { erreur: err.message.split("\n")[0] }; }
  // Reprendre (barre du haut) puis retour
  try {
    const b = p.getByRole("button", { name: /Reprendre/ }).first();
    if (await b.count()) {
      await b.click({ timeout: 3000 }); await sleep(1200);
      A.interactions.reprendre = { etat: await p.evaluate(() => document.querySelector(".hm-state")?.textContent?.trim() ?? null), bouton_apres: await p.evaluate(() => [...document.querySelectorAll("button")].map((x) => x.innerText.trim()).filter((t) => /^(Pause|Reprendre)/.test(t))) };
      A.captures.push(await shot(S, "home__avalanche__apres-reprendre"));
    } else A.interactions.reprendre = { absent: true };
  } catch (err) { A.interactions.reprendre = { erreur: err.message.split("\n")[0] }; }
  // « N en échec »
  try {
    await load(S, "home", "avalanche", "", { settle: 600 }); await sleep(1000);
    const st3 = p.locator(".hm-stat", { hasText: /en échec/ }).first();
    A.interactions.n_en_echec = { libelle: ((await st3.innerText().catch(() => "")) || "").replace(/\s+/g, " ") };
    await st3.click({ timeout: 3000 }); await sleep(900);
    const st = await p.evaluate(IN_PAGE.state);
    A.interactions.n_en_echec.h1_apres = st.h1;
    A.captures.push(await shot(S, "home__avalanche__clic-n-en-echec"));
  } catch (err) { A.interactions.n_en_echec = { ...(A.interactions.n_en_echec || {}), erreur: err.message.split("\n")[0] }; }
  A.console = agg(bucket);
  await S.close();
  A.captures = A.captures.filter(Boolean);
  save();
}
// Extraction factuelle de l'Accueil (fil Activité, barre du bas, actions sur les lignes d'échec).
const IN_PAGE_AVALANCHE = () => {
  const rows = [...document.querySelectorAll(".hm-trail .hm-node")].map((li) => {
    const txt = li.innerText.replace(/\s+/g, " ").trim();
    const els = [...li.querySelectorAll("*")].filter((e) => e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).overflow !== "visible");
    return { classe: li.className, texte: txt.slice(0, 260), tronque: els.length > 0, actions: [...li.querySelectorAll("button")].map((b) => (b.innerText || b.getAttribute("aria-label") || "").replace(/\s+/g, " ").trim().slice(0, 40)) };
  });
  const tk = document.querySelector(".ticker");
  return { lignes: rows, nb_lignes: rows.length, ticker: tk?.innerText.replace(/\s+/g, " ").trim().slice(0, 400) ?? null, etat: document.querySelector(".hm-state")?.textContent?.trim() ?? null, stats: [...document.querySelectorAll(".hm-stat")].map((e) => e.innerText.replace(/\s+/g, " ").trim()), boutons_pause: [...document.querySelectorAll("button")].map((b) => b.innerText.trim()).filter((t) => /^(Pause|Reprendre)/.test(t)) };
};

// ---------- PARTIE 5 : mesures ----------
const median = (a) => { const s = [...a].sort((x, y) => x - y); return s.length ? s[Math.floor(s.length / 2)] : null; };

const navButtons = 'nav[aria-label="Écrans"] button.nav';

async function measureScreenChange(page, buttons, label, screen) {
  return page.evaluate(({ buttons, label, screen }) => {
    const button = [...document.querySelectorAll(buttons)].find((el) =>
      el.textContent.trim().startsWith(label) || (el.getAttribute("aria-label") ?? "").startsWith(label),
    );
    if (!button) throw new Error(`Bouton introuvable : ${label}`);
    const selector = `[data-screen-ready="${CSS.escape(screen)}"]`;
    const start = performance.now();
    return new Promise((resolve, reject) => {
      const observer = new MutationObserver(check);
      const timeout = window.setTimeout(() => {
        observer.disconnect();
        reject(new Error(`Écran non chargé : ${screen}`));
      }, 10000);
      function check() {
        if (!document.querySelector(selector)?.getClientRects().length) return;
        observer.disconnect();
        window.clearTimeout(timeout);
        requestAnimationFrame(() => requestAnimationFrame(() => resolve(Math.round(performance.now() - start))));
      }
      observer.observe(document.querySelector("main.content"), { childList: true, subtree: true, attributes: true });
      button.click();
      check();
    });
  }, { buttons, label, screen });
}

async function part5(browser) {
  log("Partie 5 : mesures");
  const M = { splash_ms: [], accueil_ms: [], cortex_ms: [], fcp_ms: [] };
  for (let k = 0; k < 4; k++) {
    const S = await newSession(browser, { reduced: false, screen: "home" });
    const t0 = Date.now();
    await S.page.goto(url("normal", "", "home"), { waitUntil: "commit" });
    await S.page.waitForSelector(".splash", { state: "attached", timeout: 8000 }).catch(() => {});
    await S.page.waitForSelector(".splash", { state: "detached", timeout: 15000 }).catch(() => {});
    const tSplash = Date.now() - t0;
    await S.page.waitForSelector("h1:has-text('Ton cortex')", { timeout: 8000 }).catch(() => {});
    const tHome = Date.now() - t0;
    await S.page.waitForSelector(".cx canvas", { timeout: 10000 }).catch(() => {});
    const tCx = Date.now() - t0;
    const fcp = await S.page.evaluate(() => performance.getEntriesByName("first-contentful-paint")[0]?.startTime ?? null);
    M.splash_ms.push(tSplash); M.accueil_ms.push(tHome); M.cortex_ms.push(tCx); if (fcp) M.fcp_ms.push(Math.round(fcp));
    await S.close();
  }
  M.mediane = { splash_ms: median(M.splash_ms), accueil_ms: median(M.accueil_ms), cortex_canvas_ms: median(M.cortex_ms), fcp_ms: median(M.fcp_ms) };
  // Temps de bascule après montage et affichage de l'écran demandé.
  M.bascule_ecran_ms = {};
  for (const sc of ["normal", "many"]) {
    const S = await newSession(browser, { reduced: true, screen: "home", scenario: sc });
    await load(S, "home", sc, "", { settle: 1200 });
    M.bascule_ecran_ms[sc] = {};
    for (const [id, label] of SCREEN_LIST.filter(([i]) => !["machine", "audit", "onboarding", "home"].includes(i))) {
      const cold = await measureScreenChange(S.page, navButtons, label, id);
      const warm = [];
      for (let r = 0; r < 3; r++) {
        await measureScreenChange(S.page, navButtons, "Accueil", "home");
        warm.push(await measureScreenChange(S.page, navButtons, label, id));
      }
      const nodes = await S.page.evaluate(() => document.querySelectorAll("*").length);
      M.bascule_ecran_ms[sc][id] = { froid_ms: cold, essais: warm, mediane: median(warm), nodes };
      if (id === "queue" || id === "history") E(id).mesures[`render_${sc}_ms`] = median(warm);
      E(id).mesures[`bascule_${sc}_froid_ms`] = cold;
      E(id).mesures[`bascule_${sc}_ms`] = median(warm);
      E(id).mesures[`nodes_${sc}`] = nodes;
    }
    // Machine / Sécurité via onglets
    for (const [id, label] of [["machine", "Machine"], ["audit", "Sécurité"]]) {
      await measureScreenChange(S.page, navButtons, "Réglages", "settings");
      const cold = await measureScreenChange(S.page, '[role="tab"]', label, id);
      await measureScreenChange(S.page, navButtons, "Réglages", "settings");
      const warm = await measureScreenChange(S.page, '[role="tab"]', label, id);
      const nodes = await S.page.evaluate(() => document.querySelectorAll("*").length);
      M.bascule_ecran_ms[sc][id] = { froid_ms: cold, essais: [warm], mediane: warm, nodes };
      E(id).mesures[`bascule_${sc}_froid_ms`] = cold;
      E(id).mesures[`bascule_${sc}_ms`] = warm;
      E(id).mesures[`nodes_${sc}`] = nodes;
    }
    await S.close();
  }
  // nombre de nœuds home
  R.mesures = M;
  save();
}

// ---------- résumé Markdown ----------
function writeResume() {
  const L = [];
  const k = R.clavier;
  L.push("# Parcours UI : résumé", "", `Généré le ${R.meta.date} (${R.meta.navigateur}, ${R.meta.base}). ${R.captures.length} captures dans \`screens/\`.`, "");
  const m = R.mesures;
  if (m?.mediane) L.push("## Mesures globales", "", `- Disparition du splash (médiane de 4 essais, mouvement normal) : **${m.mediane.splash_ms} ms** (essais : ${m.splash_ms.join(", ")})`, `- Accueil visible (titre « Ton cortex ») : **${m.mediane.accueil_ms} ms** ; canvas du cortex : **${m.mediane.cortex_canvas_ms ?? "n/a"} ms** ; FCP : ${m.mediane.fcp_ms ?? "n/a"} ms`, "");
  L.push("## Par écran", "");
  for (const [id] of SCREENS) {
    const e = R.ecrans[id];
    if (!e) continue;
    const c = e.clics;
    L.push(`### ${e.label} (\`${id}\`)`, "");
    if (c) {
      const rien = c.elements.filter((x) => x.rien);
      const imp = c.elements.filter((x) => x.effet.some((t) => t.startsWith("clic impossible")));
      const nocl = c.elements.filter((x) => (x.escape_ferme === false));
      L.push(`- Éléments énumérés : ${c.total_enumeres} ; cliqués : ${c.cliques} ; doublons ignorés (au-delà de 3 par type) : ${c.ignores_doublons}${c.non_cliques_cap ? `; non cliqués (plafond) : ${c.non_cliques_cap}` : ""} ; désactivés : ${c.desactives.length}.`);
      const open = c.elements.filter((x) => x.effet.some((t) => /overlay|écran|toast/.test(t)));
      L.push(`- Ce qui s'ouvre/change : ${open.length ? open.map((x) => `« ${x.libelle} » → ${x.effet.filter((t) => /overlay|écran|toast/.test(t)).join(" ; ").slice(0, 110)}`).slice(0, 12).join(" | ") : "rien de notable"}`);
      L.push(`- Boutons sans retour visible (${rien.length}) : ${rien.length ? rien.map((x) => `« ${x.libelle} » (${x.role})`).join(", ") : "aucun"}`);
      L.push(`- Clics impossibles (interceptés/masqués) : ${imp.length ? imp.map((x) => `« ${x.libelle} » : ${x.effet[0]}`).join(" ; ") : "aucun"}`);
      L.push(`- Overlays qui ne se ferment pas à Échap : ${nocl.length ? nocl.map((x) => `« ${x.libelle} » (${(x.escape_reste || []).join(", ")})`).join(", ") : "aucun"}${c.elements.filter((x) => x.escape_ferme === true).length ? ` (${c.elements.filter((x) => x.escape_ferme === true).length} se ferment bien)` : ""}`);
      if (c.sans_nom.length) L.push(`- Éléments cliquables sans nom accessible : ${c.sans_nom.length} (${c.sans_nom.slice(0, 5).map((s) => `${s.tag}.${s.cls}`).join(", ")})`);
      const conf = c.elements.filter((x) => x.confirmation);
      if (conf.length) L.push(`- Confirmation d'une action destructrice : ${conf.map((x) => `« ${x.libelle} » → toasts ${JSON.stringify(x.confirmation.toasts)}`).join(" ; ")}`);
      if (c.erreur) L.push(`- ERREUR de parcours : ${c.erreur}`);
    }
    const cons = e.console.filter((x) => x.type !== "info");
    const uniq = new Map();
    for (const x of cons) { const key = `${x.type}|${x.text}`; if (!uniq.has(key)) uniq.set(key, { ...x, ctxs: new Set() }); uniq.get(key).ctxs.add(x.ctx); }
    L.push(`- Console (erreurs/avertissements uniques) : ${uniq.size ? "" : "aucun"}`);
    for (const x of [...uniq.values()].slice(0, 8)) L.push(`  - [${x.type}] ${x.text.slice(0, 160)} (${[...x.ctxs].slice(0, 4).join(", ")})`);
    const ovf = [];
    for (const [sz, d] of Object.entries(e.normal)) if (d.debordements) ovf.push(...d.debordements.items.map((i) => `${sz}: ${i.kind} ${i.el} « ${i.texte} »`), ...(d.debordements.pageScrollX ? [`${sz}: défilement horizontal de la page (${d.debordements.docScrollW}px)`] : []));
    for (const [sc, d] of Object.entries(e.scenarios)) if (d.debordements) ovf.push(...d.debordements.items.map((i) => `${sc}: ${i.kind} ${i.el} « ${i.texte} »`), ...(d.debordements.pageScrollX ? [`${sc}: défilement horizontal de la page`] : []));
    const seen = new Set();
    const ovfU = ovf.filter((x) => !seen.has(x) && seen.add(x));
    L.push(`- Débordements/troncatures (${ovfU.length}) : ${ovfU.slice(0, 8).join(" | ") || "aucun"}`);
    const me = e.mesures || {};
    L.push(`- Nœuds DOM en normal : ${e.normal["1440x900"]?.nodes ?? "?"} (1440 px), ${e.normal["1024x700"]?.nodes ?? "?"} (1024 px). En many : ${e.scenarios.many?.nodes ?? "?"}.`);
    L.push(`- Bascule normal/many à froid (${me.bascule_normal_froid_ms ?? "?"}/${me.bascule_many_froid_ms ?? "?"} ms) et à chaud (${me.bascule_normal_ms ?? "?"}/${me.bascule_many_ms ?? "?"} ms).`);
    L.push("");
  }
  if (k) {
    L.push("## Clavier", "");
    L.push(`- Ordre de focus (25 Tab) : ${k.tab_order.map((t) => (t.vide ? `${t.n}:(rien)` : `${t.n}:${t.aria || t.texte || t.tag}`)).join(" → ")}`);
    L.push(`- Tab sans indicateur de focus visible : ${k.tab_sans_indicateur?.length ?? "?"} ${k.tab_sans_indicateur?.length ? "(" + k.tab_sans_indicateur.join(" ; ") + ")" : ""}`);
    L.push(`- Palette ⌘K : ouverture ${JSON.stringify(k.palette.ouverture)}, Échap ferme : ${k.palette.echap_ferme}, Ctrl+K ouvre : ${k.palette.ctrl_k_ouvre}, clic fond ferme : ${k.palette.clic_fond_ferme}; options après « cours » : ${(k.palette.options_apres_cours || []).length}; après Entrée : ${JSON.stringify(k.palette.apres_entree)}`);
    L.push(`- ⌘⇧P : ${JSON.stringify(k.raccourcis["Meta+Shift+P"])}`);
    L.push(`- ⌘0..9/F : ${Object.entries(k.raccourcis.ecrans || {}).map(([a, b]) => `${a}→${b.ecran || b.h1} (attendu ${b.attendu})`).join(" ; ")}`);
    L.push(`- ⌘B : ${JSON.stringify(k.raccourcis["Meta+B"])}`, `- Cortex touche I : ${JSON.stringify(k.cortex)}`, "");
  }
  if (R.onboarding) {
    L.push("## Onboarding (vaults=0)", "", `- ${R.onboarding.etapes.length} étapes capturées ; dernière : ${R.onboarding.etapes.at(-1)?.finale ? "écran final atteint" : "écran final NON atteint " + (R.onboarding.etapes.at(-1)?.blocage ?? "")}`, "");
    for (const s of R.onboarding.etapes) L.push(`  - étape ${s.n} : ${s.titre || s.h1} ${s.blocage ? "(BLOCAGE: " + s.blocage + ")" : ""}`);
    L.push("");
  }
  if (R.avalanche) {
    const A = R.avalanche;
    L.push("## Scénario avalanche", "", "Accueil saturé d'échecs (`?scenario=avalanche`) : ≈ 900 en attente, ~90 en cours, ~210 en échec, rafale de 17 échecs récents en tête de `listJobs`, moteur en pause globale, nouvel échec toutes les ~2 s.", "");
    for (const [sz, d] of Object.entries(A.accueil || {})) {
      L.push(`### Accueil ${sz}`, "", `- État : ${d.etat} ; boutons pause/reprise : ${JSON.stringify(d.boutons_pause)} ; compteurs : ${d.stats.join(" | ")}`, `- Fil Activité : ${d.nb_lignes} ligne(s), dont ${d.lignes.filter((l) => /t-bad|t-err|t-fail|échec/i.test(l.classe + l.texte)).length} d'échec ; lignes tronquées : ${d.lignes.filter((l) => l.tronque).length}`);
      for (const l of d.lignes) L.push(`  - \`${l.classe}\`${l.tronque ? " [tronquée]" : ""} ${l.texte}${l.actions.length > 1 ? ` — actions : ${l.actions.join(" / ")}` : ""}`);
      L.push(`- Barre du bas : ${d.ticker ?? "absente"}`, "");
    }
    L.push("### Interactions", "", ...Object.entries(A.interactions || {}).map(([k2, v]) => `- ${k2} : ${JSON.stringify(v)}`), "", `Captures : ${(A.captures || []).map((c) => `\`${c}\``).join(", ")}`, "");
  }
  L.push("## Requêtes réseau externes", "", R.reseau_externe.length ? R.reseau_externe.map((h) => `- ${h} (bloquée par le script)`).join("\n") : "- aucune vers un hôte autre que 127.0.0.1/localhost", "");
  fs.writeFileSync(path.join(DATA, "parcours-resume.md"), L.join("\n"));
}

// ---------- main ----------
const browser = await chromium.launch({ headless: true, executablePath: process.env.CHROMIUM_PATH, args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
try {
  if (PARTS.has("1")) await part1(browser);
  if (PARTS.has("2")) await part2(browser);
  if (PARTS.has("3")) await part3(browser);
  if (PARTS.has("4")) await part4(browser);
  if (PARTS.has("5")) await part5(browser);
  if (PARTS.has("6")) await part6(browser);
} finally {
  save();
  writeResume();
  await browser.close();
}
log("Terminé :", shotSet.size, "captures,", OUT);
