// Logique pure de l'écran Recherche : découpage des extraits, surlignage en
// texte (jamais d'HTML), filtres par coffre, requêtes récentes.
import type { SearchHit } from "../../ipc/api";

/** Morceau de texte ; `hit` = terme trouvé (affiché en <mark>, contenu en texte). */
export interface Segment {
  text: string;
  hit: boolean;
}

const OPEN = ">>> ";
const CLOSE = " <<<";

/**
 * Découpe un extrait du moteur (`snippet()` FTS5 : termes entre `>>> ` et ` <<<`)
 * en segments. Robuste : marqueur orphelin = texte normal, segments vides retirés.
 */
export function parseSnippet(snippet: string): Segment[] {
  const out: Segment[] = [];
  let rest = snippet;
  while (rest.length) {
    const a = rest.indexOf(OPEN);
    if (a < 0) break;
    const b = rest.indexOf(CLOSE, a + OPEN.length);
    if (b < 0) break;
    push(out, rest.slice(0, a), false);
    push(out, rest.slice(a + OPEN.length, b), true);
    rest = rest.slice(b + CLOSE.length);
  }
  push(out, rest, false);
  return out;
}

function push(out: Segment[], text: string, hit: boolean) {
  if (!text) return;
  const prev = out[out.length - 1];
  if (prev && prev.hit === hit) prev.text += text;
  else out.push({ text, hit });
}

/** Minuscule sans accents, **un caractère pour un caractère** (les index restent alignés). */
export function fold(s: string): string {
  let o = "";
  for (const ch of s) {
    const base = ch.normalize("NFD").replace(/[̀-ͯ]/g, "").toLowerCase();
    // ex. « ß » → « ss » : on garde une seule lettre pour ne pas décaler les index
    o += (base[0] ?? ch).padEnd(ch.length, " ");
  }
  return o;
}

/** Mots de la requête (≥ 2 caractères, lettres / chiffres / `_` / `-`), repliés. */
export function queryTerms(q: string): string[] {
  const seen = new Set<string>();
  for (const raw of q.split(/\s+/)) {
    const w = fold(raw.replace(/[^\p{L}\p{N}_-]/gu, ""));
    if (w.length >= 2) seen.add(w);
  }
  return [...seen];
}

/**
 * Surligne les termes (préfixes, sans accents ni casse) dans un texte libre,
 * comme le moteur (`terme*`). Sert aux titres et chemins.
 */
export function highlight(text: string, terms: string[]): Segment[] {
  if (!terms.length || !text) return text ? [{ text, hit: false }] : [];
  const f = fold(text);
  const marks = new Uint8Array(text.length);
  for (const t of terms) {
    let i = f.indexOf(t);
    while (i >= 0) {
      // préfixe de mot : début du texte ou précédé d'un séparateur
      if (i === 0 || !/[\p{L}\p{N}]/u.test(f[i - 1])) marks.fill(1, i, i + t.length);
      i = f.indexOf(t, i + 1);
    }
  }
  const out: Segment[] = [];
  for (let i = 0; i < text.length; i++) push(out, text[i], marks[i] === 1);
  return out;
}

/** Nombre de résultats par coffre, dans l'ordre d'apparition. */
export function vaultCounts(hits: SearchHit[]): [string, number][] {
  const m = new Map<string, number>();
  for (const h of hits) m.set(h.vault, (m.get(h.vault) ?? 0) + 1);
  return [...m];
}

/** Coffres proposés en filtre : ceux du profil, puis ceux vus dans les résultats. */
export function vaultOptions(profileVaults: string[], hits: SearchHit[]): string[] {
  const out = [...profileVaults];
  for (const h of hits) if (!out.includes(h.vault)) out.push(h.vault);
  return out;
}

/** Filtre (ensemble vide = tous les coffres). */
export function filterHits(hits: SearchHit[], vaults: ReadonlySet<string>): SearchHit[] {
  return vaults.size ? hits.filter((h) => vaults.has(h.vault)) : hits;
}

/** Ajoute ou retire un coffre du filtre (renvoie un nouvel ensemble). */
export function toggleVault(sel: ReadonlySet<string>, vault: string): Set<string> {
  const n = new Set(sel);
  if (n.has(vault)) n.delete(vault);
  else n.add(vault);
  return n;
}

/** `01-Cours/Algèbre/Groupes` → { folder: "01-Cours/Algèbre", name: "Groupes" }. */
export function splitPath(path: string): { folder: string; name: string } {
  const p = path.replace(/\\/g, "/").replace(/\.md$/i, "");
  const i = p.lastIndexOf("/");
  return i < 0 ? { folder: "", name: p } : { folder: p.slice(0, i), name: p.slice(i + 1) };
}

/** Requêtes récentes : la plus récente en tête, sans doublon (casse ignorée), bornée. */
export function pushRecent(list: string[], q: string, max = 6): string[] {
  const t = q.trim();
  if (!t) return list;
  return [t, ...list.filter((x) => x.toLowerCase() !== t.toLowerCase())].slice(0, max);
}

/** Pertinence relative (0..1) pour la jauge du résultat, par rapport au meilleur. */
export function relevance(score: number, best: number): number {
  if (!(best > 0) || !(score > 0)) return 0;
  return Math.max(0, Math.min(1, score / best));
}

/** Déplacement clavier dans une liste : borné, -1 = retour au champ de saisie. */
export function stepIndex(cur: number, delta: number, len: number): number {
  if (len <= 0) return -1;
  const next = cur + delta;
  if (next < 0) return -1;
  return Math.min(next, len - 1);
}
