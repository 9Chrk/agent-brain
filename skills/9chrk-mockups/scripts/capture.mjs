#!/usr/bin/env node
/**
 * Captures automatiques (headless) : pages × breakpoints × thèmes → docs/screenshots/.
 *
 * Usage :
 *   node capture.mjs                               maquettes HTML de docs/design/maquettes/*.html
 *   node capture.mjs --base-url http://localhost:5173 --config docs/screenshots/captures.json
 *   node capture.mjs --only accueil --out /tmp/shots
 *
 * Configuration JSON facultative (--config) :
 *   { "baseUrl": "http://localhost:5173", "pages": [{ "name": "accueil", "path": "/" }],
 *     "breakpoints": { "mobile": 390, "tablette": 834, "bureau": 1440 },
 *     "themes": ["clair", "sombre"], "out": "docs/screenshots", "fullPage": true }
 * Thème « clair »/« light » → prefers-color-scheme: light + data-theme="light" (idem sombre/dark).
 * Navigateur : Playwright (Chromium) en headless strict, jamais de fenêtre visible.
 */
import { createRequire } from 'node:module';
import { execSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { basename, join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const DEFAULTS = {
  breakpoints: { mobile: 390, tablette: 834, bureau: 1440 },
  themes: ['clair'],
  out: 'docs/screenshots',
  fullPage: true,
};
const THEME_MAP = { clair: 'light', light: 'light', sombre: 'dark', dark: 'dark' };

/** Lit les options de la ligne de commande (--clé valeur) dans un objet. */
function parseArgs(argv) {
  const args = {};
  for (let i = 0; i < argv.length; i += 1) {
    if (!argv[i].startsWith('--')) continue;
    const next = argv[i + 1];
    // Option sans valeur (drapeau) si la suivante est une autre option ou absente.
    args[argv[i].slice(2)] = next === undefined || next.startsWith('--') ? true : argv[++i];
  }
  return args;
}

/** Charge Playwright depuis le projet, depuis ce script ou depuis l'installation globale de npm. */
function loadPlaywright() {
  const roots = [join(process.cwd(), 'noop.js'), import.meta.url];
  try { roots.push(join(execSync('npm root -g', { encoding: 'utf8' }).trim(), 'noop.js')); } catch { /* npm absent */ }
  for (const root of roots) {
    try { return createRequire(root)('playwright'); } catch { /* essai suivant */ }
  }
  console.error('✗ Playwright introuvable : npm i -D playwright && npx playwright install chromium\n' +
    '  (ou capturer avec agent-browser en headless, voir references/captures.md)');
  process.exit(2);
}

/** Thèmes par défaut : ceux déclarés dans le front matter de docs/design/DA.md (`themes: [clair, sombre]`). */
function themesFromDa() {
  const da = 'docs/design/DA.md';
  if (!existsSync(da)) return null;
  const match = readFileSync(da, 'utf8').match(/^themes:\s*\[([^\]]*)\]/m);
  return match ? match[1].split(',').map((t) => t.trim()).filter(Boolean) : null;
}

/** Construit la configuration finale : défauts < DA.md < fichier --config < options. */
function buildConfig(args) {
  const file = args.config ? JSON.parse(readFileSync(args.config, 'utf8')) : {};
  const config = { ...DEFAULTS, themes: themesFromDa() ?? DEFAULTS.themes, ...file };
  if (args['base-url']) config.baseUrl = args['base-url'];
  if (args.out) config.out = args.out;
  if (!config.pages) config.pages = mockupPages(args.dir ?? 'docs/design/maquettes');
  if (args.only) config.pages = config.pages.filter((p) => p.name === args.only);
  return config;
}

/** Liste les maquettes HTML statiques comme pages à capturer. */
function mockupPages(dir) {
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .filter((f) => f.endsWith('.html'))
    .map((f) => ({ name: basename(f, '.html'), url: pathToFileURL(resolve(dir, f)).href }));
}

/** URL absolue d'une page (fichier local ou chemin relatif à baseUrl). */
function pageUrl(page, config) {
  if (page.url) return page.url;
  if (!config.baseUrl) throw new Error(`page « ${page.name} » : ni url ni baseUrl`);
  return new URL(page.path ?? '/', config.baseUrl).href;
}

/** Capture une page pour un breakpoint et un thème ; renvoie le chemin du PNG. */
async function shoot(browser, page, [label, width], theme, config) {
  const scheme = THEME_MAP[theme] ?? theme;
  const context = await browser.newContext({
    viewport: { width, height: 900 }, deviceScaleFactor: 2, colorScheme: scheme, reducedMotion: 'reduce',
  });
  const tab = await context.newPage();
  await tab.addInitScript((value) => {
    document.addEventListener('DOMContentLoaded', () => document.documentElement.setAttribute('data-theme', value));
  }, scheme);
  await tab.goto(pageUrl(page, config), { waitUntil: 'networkidle' });
  await tab.evaluate(async () => { await document.fonts.ready; });
  const file = join(config.out, `${page.name}--${label}--${theme}.png`);
  await tab.screenshot({ path: file, fullPage: config.fullPage !== false });
  await context.close();
  return file;
}

/** Écrit docs/screenshots/index.md : la liste des captures, pratique pour le README. */
function writeIndex(files, config) {
  const lines = ['# Captures', '', '> Générées par `9chrk-mockups/scripts/capture.mjs` — ne pas éditer.', ''];
  for (const file of files) lines.push(`![${basename(file, '.png')}](${basename(file)})`);
  writeFileSync(join(config.out, 'index.md'), `${lines.join('\n')}\n`);
}

/** Point d'entrée : capture toutes les combinaisons et résume. */
async function main() {
  const args = parseArgs(process.argv.slice(2));
  if (args.help || args.h) { console.log('Voir l\'en-tête de capture.mjs pour l\'usage.'); return; }
  const config = buildConfig(args);
  if (!config.pages.length) { console.error('✗ aucune page à capturer (maquettes HTML ou --config)'); process.exit(1); }
  mkdirSync(config.out, { recursive: true });
  const { chromium } = loadPlaywright();
  const browser = await chromium.launch({ headless: true });
  const files = [];
  try {
    for (const page of config.pages) {
      for (const [label, width] of Object.entries(config.breakpoints)) {
        for (const theme of config.themes) {
          files.push(await shoot(browser, page, [label, width], theme, config));
          console.log(`✓ ${page.name} · ${label} (${width}px) · ${theme}`);
        }
      }
    }
  } finally {
    await browser.close();
  }
  writeIndex(files, config);
  console.log(`${files.length} capture(s) dans ${config.out}/`);
}

main().catch((err) => { console.error(`✗ ${err.message}`); process.exit(1); });
