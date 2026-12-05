#!/usr/bin/env node
/**
 * Convertit docs/design/tokens.json (format DTCG) en variables CSS utilisables par les maquettes.
 *
 * Usage : node tokens-css.mjs [docs/design/tokens.json] [docs/design/maquettes/tokens.css]
 *
 * - Les groupes hors `theme` deviennent des variables globales : color.neutral.900 → --color-neutral-900.
 * - Chaque thème `theme.<nom>` devient un bloc [data-theme="<nom>"] : theme.light.bg → --bg.
 *   Le premier thème est aussi appliqué à :root (thème par défaut).
 * - Les alias {color.neutral.900} deviennent var(--color-neutral-900).
 */
import { readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { dirname } from 'node:path';

/** Aplati l'arbre de tokens en paires [chemin, valeur] en lisant `$value` / `value`. */
function flatten(node, path = []) {
  if (node && typeof node === 'object') {
    for (const key of ['$value', 'value']) {
      if (key in node && typeof node[key] !== 'object') return [[path, String(node[key])]];
    }
    return Object.entries(node)
      .filter(([key]) => !key.startsWith('$'))
      .flatMap(([key, child]) => flatten(child, [...path, key]));
  }
  return typeof node === 'string' || typeof node === 'number' ? [[path, String(node)]] : [];
}

/** Transforme un chemin en nom de variable CSS (--color-neutral-900). */
function varName(path) {
  return `--${path.join('-').replace(/[^a-zA-Z0-9-]/g, '-')}`;
}

/** Remplace les alias {a.b.c} par var(--a-b-c) ; les références aux thèmes perdent le préfixe. */
function resolveAliases(value) {
  return value.replace(/\{([^}]+)\}/g, (_, ref) => {
    const parts = ref.split('.');
    return `var(${varName(parts[0] === 'theme' ? parts.slice(2) : parts)})`;
  });
}

/** Construit le texte CSS complet à partir des paires aplaties. */
function buildCss(pairs) {
  const globals = pairs.filter(([path]) => path[0] !== 'theme');
  const themes = new Map();
  for (const [path, value] of pairs.filter(([p]) => p[0] === 'theme' && p.length > 2)) {
    if (!themes.has(path[1])) themes.set(path[1], []);
    themes.get(path[1]).push([path.slice(2), value]);
  }
  const block = (selector, entries) =>
    `${selector} {\n${entries.map(([p, v]) => `  ${varName(p)}: ${resolveAliases(v)};`).join('\n')}\n}\n`;
  const names = [...themes.keys()];
  let css = '/* Généré par 9chrk-mockups/scripts/tokens-css.mjs — ne pas éditer à la main. */\n';
  css += block(':root', globals);
  names.forEach((name, i) => {
    const selector = i === 0 ? `:root, [data-theme="${name}"]` : `[data-theme="${name}"]`;
    css += block(selector, themes.get(name));
  });
  return { css, names };
}

/** Point d'entrée : lit le JSON, écrit le CSS et résume ce qui a été généré. */
function main() {
  const [src = 'docs/design/tokens.json', out = 'docs/design/maquettes/tokens.css'] = process.argv.slice(2);
  if (src === '-h' || src === '--help') {
    console.log('Usage : node tokens-css.mjs [tokens.json] [sortie.css]');
    return;
  }
  const { css, names } = buildCss(flatten(JSON.parse(readFileSync(src, 'utf8'))));
  mkdirSync(dirname(out), { recursive: true });
  writeFileSync(out, css);
  console.log(`✓ ${out} (thèmes : ${names.join(', ') || 'aucun'})`);
}

main();
