// Titre qui se « décode » : chaque lettre passe brièvement par les glyphes du fond ASCII
// avant de se fixer, de gauche à droite avec un léger désordre. Logique pure (testée).

/** Glyphes de passage : la rampe braille du fond ASCII, sans le blanc. */
export const DECODE_GLYPHS = "⠂⠒⠖⠶⠷⠿⡿⣿";

/** Hachage entier déterministe (stable d'un rendu à l'autre). */
function hash(a: number, b: number): number {
  let h = Math.imul(a ^ 0x9e3779b9, 0x85ebca6b) ^ Math.imul(b + 0x632be5ab, 0xc2b2ae35);
  h ^= h >>> 15;
  h = Math.imul(h, 0x27d4eb2f);
  return (h ^ (h >>> 13)) >>> 0;
}

/** Instant (0..1) où la lettre `i` sur `n` se fixe : ordre de lecture + un peu de désordre. */
export function settleAt(i: number, n: number, seed = 0): number {
  const order = n <= 1 ? 0 : i / (n - 1);
  const jitter = (hash(seed, i) % 1000) / 1000;
  return Math.min(1, order * 0.62 + jitter * 0.3);
}

/**
 * Image du titre à l'instant `t` (0..1). Les espaces et la ponctuation restent en place
 * (la forme du mot se lit tout de suite) ; à t ≥ 1 le texte est intact.
 */
export function decodeFrame(text: string, t: number, seed = 0): string {
  if (t >= 1) return text;
  const chars = Array.from(text);
  const n = chars.length;
  const tick = Math.floor(t * 24);
  return chars
    .map((c, i) => {
      if (!/[\p{L}\p{N}]/u.test(c)) return c;
      if (t >= settleAt(i, n, seed)) return c;
      return DECODE_GLYPHS[hash(seed + tick, i) % DECODE_GLYPHS.length];
    })
    .join("");
}
