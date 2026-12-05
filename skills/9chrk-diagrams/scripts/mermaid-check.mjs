#!/usr/bin/env node
/**
 * Vérifie les diagrammes des fichiers Markdown (décision K) :
 *  1. chaque bloc ```mermaid a une syntaxe valide — rendu réel avec mmdc (@mermaid-js/mermaid-cli)
 *     s'il est installé, sinon contrôle léger (type déclaré, `end` équilibrés, crochets et guillemets) ;
 *  2. aucun schéma ASCII bricolé (flèches et boîtes en caractères) ne remplace un vrai diagramme ;
 *     les arborescences de fichiers (├── └──) restent permises.
 *
 * Usage : node mermaid-check.mjs [FICHIER.md | DOSSIER]...   (défaut : dossier courant)
 *         --light   force le contrôle léger même si mmdc est présent
 * Code de sortie : 0 conforme, 1 au moins une erreur.
 */
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, readdirSync, statSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const TYPES = ['flowchart', 'graph', 'sequenceDiagram', 'classDiagram', 'stateDiagram', 'stateDiagram-v2',
  'erDiagram', 'gantt', 'timeline', 'journey', 'pie', 'mindmap', 'gitGraph', 'C4Context', 'C4Container',
  'C4Component', 'C4Dynamic', 'quadrantChart', 'requirementDiagram', 'sankey-beta', 'xychart-beta', 'block-beta'];
const OPENERS = /^\s*(subgraph|loop|alt|opt|par|critical|break|rect|box)\b/;
const ASCII_ARROW = /(-{2,}>|<-{2,}|={2,}>|─+[►>]|[◄<]─+|-->|\|\s*v\s*$|^\s*v\s*$)/;
const ASCII_BOX = /(\+-{3,}\+|┌─|└─.*┘|╔═|\[[^\]]+\]\s*-+>|[▼▲↓↑►◄→←])/;
const SKIP_DIRS = new Set(['.git', 'node_modules', 'target', 'dist', 'build', '.venv']);

/** Liste récursivement les fichiers .md des chemins donnés. */
function markdownFiles(paths) {
  const out = [];
  for (const path of paths) {
    const info = statSync(path);
    if (info.isFile() && path.endsWith('.md')) out.push(path);
    if (info.isDirectory()) {
      for (const entry of readdirSync(path)) {
        if (!SKIP_DIRS.has(entry)) out.push(...markdownFiles([join(path, entry)]));
      }
    }
  }
  return out;
}

/** Extrait les blocs de code : [{ lang, body, line }]. */
function codeBlocks(text) {
  const blocks = [];
  const lines = text.split('\n');
  for (let i = 0; i < lines.length; i += 1) {
    const open = lines[i].match(/^\s*(```+|~~~+)\s*([\w-]*)/);
    if (!open) continue;
    const start = i;
    const body = [];
    for (i += 1; i < lines.length && !lines[i].trim().startsWith(open[1]); i += 1) body.push(lines[i]);
    blocks.push({ lang: open[2].toLowerCase(), body: body.join('\n'), line: start + 1 });
  }
  return blocks;
}

/** Contrôle léger d'un diagramme Mermaid ; renvoie la liste des problèmes. */
function lightCheck(body) {
  const lines = body.split('\n').filter((l) => l.trim() && !l.trim().startsWith('%%'));
  if (!lines.length) return ['bloc vide'];
  const type = lines[0].trim().split(/\s+/)[0];
  const problems = TYPES.includes(type) ? [] : [`type de diagramme inconnu « ${type} »`];
  if (/^(flowchart|graph|sequenceDiagram)$/.test(type)) {
    const opened = lines.filter((l) => OPENERS.test(l)).length;
    const closed = lines.filter((l) => /^\s*end\s*$/.test(l)).length;
    if (opened !== closed) problems.push(`${opened} bloc(s) ouvert(s) pour ${closed} « end »`);
  }
  // Les cardinalités d'erDiagram (||--o{, }|..|{) contiennent des accolades qui ne s'ouvrent pas.
  const stripped = body.replace(/[|}{o]{2}(--|\.\.)[|}{o]{2}/g, '--');
  for (const [open, close] of [['[', ']'], ['(', ')'], ['{', '}']]) {
    const count = (c) => stripped.split(c).length - 1;
    if (count(open) !== count(close)) problems.push(`« ${open} » et « ${close} » déséquilibrés`);
  }
  if ((body.match(/"/g) || []).length % 2) problems.push('guillemet non fermé');
  return problems;
}

/** Rend le diagramme avec mmdc ; renvoie la liste des problèmes (vide si le rendu réussit). */
function renderCheck(body, dir) {
  const input = join(dir, 'd.mmd');
  writeFileSync(input, body);
  try {
    execFileSync('mmdc', ['-q', '-i', input, '-o', join(dir, 'd.svg')], { stdio: 'pipe' });
    return [];
  } catch (err) {
    const message = `${err.stderr || err.message}`.split('\n').find((l) => /error|Parse/i.test(l));
    return [`rendu impossible : ${(message || 'erreur mmdc').trim()}`];
  }
}

/** Vrai si un bloc non Mermaid ressemble à un schéma ASCII (et pas à une arborescence de fichiers). */
function looksLikeAsciiDiagram(block) {
  if (['mermaid', 'sh', 'bash', 'console', 'json', 'yaml', 'toml', 'markdown', 'md', 'html'].includes(block.lang)) return false;
  // Les commentaires HTML (<!-- … -->) ne sont pas des flèches.
  const lines = block.body.replace(/<!--[\s\S]*?-->/g, '').split('\n');
  const tree = lines.filter((l) => /[├└]──/.test(l)).length;
  const drawn = lines.filter((l) => ASCII_ARROW.test(l) || ASCII_BOX.test(l)).length;
  return drawn >= 2 && drawn > tree;
}

/** Détecte si mmdc est disponible (sinon contrôle léger). */
function hasMmdc() {
  try { execFileSync('mmdc', ['--version'], { stdio: 'pipe' }); return true; } catch { return false; }
}

/** Point d'entrée : parcourt les fichiers et imprime les problèmes. */
function main() {
  const args = process.argv.slice(2);
  if (args.includes('-h') || args.includes('--help')) { console.log('Voir l\'en-tête du script.'); return; }
  const render = !args.includes('--light') && hasMmdc();
  const files = markdownFiles(args.filter((a) => !a.startsWith('--')).length ? args.filter((a) => !a.startsWith('--')) : ['.']);
  const dir = mkdtempSync(join(tmpdir(), 'mermaid-'));
  let errors = 0;
  let diagrams = 0;
  for (const file of files) {
    for (const block of codeBlocks(readFileSync(file, 'utf8'))) {
      if (block.lang === 'mermaid') {
        diagrams += 1;
        for (const p of render ? renderCheck(block.body, dir) : lightCheck(block.body)) {
          console.log(`✗ ${file}:${block.line} : ${p}`); errors += 1;
        }
      } else if (looksLikeAsciiDiagram(block)) {
        console.log(`✗ ${file}:${block.line} : schéma ASCII — le remplacer par un diagramme Mermaid`); errors += 1;
      }
    }
  }
  rmSync(dir, { recursive: true, force: true });
  console.log(`${diagrams} diagramme(s) dans ${files.length} fichier(s) · vérification ${render ? 'par rendu (mmdc)' : 'légère'} · ${errors} erreur(s)`);
  process.exit(errors ? 1 : 0);
}

main();
