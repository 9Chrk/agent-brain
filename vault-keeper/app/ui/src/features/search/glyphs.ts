// Conversion « image → glyphes » (pure, testée) : une carte de luminance
// (0 = noir, 1 = blanc) est réduite à la grille de cellules puis traduite en
// caractères fins, du plus léger au plus dense — rendu façon gravure.

/** Rampe de densité d'encre, du vide au plein. Hachures horizontales au milieu. */
export const RAMP = " .·,:;-~=+*cxoe%#&@";

/** Glyphe pour une densité 0..1 (bornée). */
export function glyphFor(ink: number, ramp: string = RAMP): string {
  const v = ink <= 0 ? 0 : ink >= 1 ? 1 : ink;
  return ramp[Math.min(ramp.length - 1, Math.round(v * (ramp.length - 1)))];
}

/** Quantifie 0..1 en `levels` paliers (0..levels-1) : un palier = une couleur de tracé. */
export function quantize(v: number, levels: number): number {
  const c = v <= 0 ? 0 : v >= 1 ? 1 : v;
  return Math.min(levels - 1, Math.floor(c * levels));
}

/**
 * Réduit une image de luminance `w × h` à `cols × rows` par moyenne de boîtes
 * (anticrénelage : l'image source est généralement suréchantillonnée).
 */
export function downsample(lum: ArrayLike<number>, w: number, h: number, cols: number, rows: number): Float32Array {
  const out = new Float32Array(cols * rows);
  for (let r = 0; r < rows; r++) {
    const y0 = Math.floor((r * h) / rows), y1 = Math.max(y0 + 1, Math.floor(((r + 1) * h) / rows));
    for (let c = 0; c < cols; c++) {
      const x0 = Math.floor((c * w) / cols), x1 = Math.max(x0 + 1, Math.floor(((c + 1) * w) / cols));
      let s = 0, n = 0;
      for (let y = y0; y < y1 && y < h; y++) for (let x = x0; x < x1 && x < w; x++) {
        s += lum[y * w + x];
        n++;
      }
      out[r * cols + c] = n ? s / n : 0;
    }
  }
  return out;
}

/**
 * Densité d'encre d'une luminance selon le support : sur fond sombre, la
 * lumière est tracée (encre = luminance) ; sur papier clair, l'ombre l'est.
 */
export function inkOf(lum: number, darkPaper: boolean): number {
  return darkPaper ? lum : 1 - lum;
}

/** Grille de luminance → lignes de texte (utile aux tests et au débogage). */
export function toGlyphRows(lum: ArrayLike<number>, cols: number, rows: number, darkPaper = true, ramp = RAMP): string[] {
  const lines: string[] = [];
  for (let r = 0; r < rows; r++) {
    let s = "";
    for (let c = 0; c < cols; c++) s += glyphFor(inkOf(lum[r * cols + c], darkPaper), ramp);
    lines.push(s);
  }
  return lines;
}

/** `#rgb`, `#rrggbb` ou `#rrggbbaa` → [r, g, b] (repli gris). */
export function parseHex(c: string): [number, number, number] {
  const m = /^#?([0-9a-f]{3,8})$/i.exec(c.trim());
  if (!m) return [128, 128, 128];
  let h = m[1];
  if (h.length === 3 || h.length === 4) h = [...h.slice(0, 3)].map((x) => x + x).join("");
  const n = parseInt(h.slice(0, 6), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

/** Mélange linéaire de deux couleurs → `rgb(…)`. */
export function mix(a: [number, number, number], b: [number, number, number], t: number): string {
  const k = t <= 0 ? 0 : t >= 1 ? 1 : t;
  const f = (i: number) => Math.round(a[i] + (b[i] - a[i]) * k);
  return `rgb(${f(0)},${f(1)},${f(2)})`;
}
