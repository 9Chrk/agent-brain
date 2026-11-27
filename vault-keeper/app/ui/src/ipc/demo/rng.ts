// PRNG à graine fixe et petits utilitaires déterministes (aucun Math.random dans le backend de démo).

export type Rng = () => number;

/** Mulberry32 : suite pseudo-aléatoire reproductible à partir d'une graine entière. */
export function mulberry32(seed: number): Rng {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Hachage FNV-1a 32 bits d'une chaîne (graine dérivée d'un identifiant). */
export function hashStr(s: string): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < s.length; i++) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 0x01000193);
  }
  return h >>> 0;
}

export const int = (r: Rng, min: number, max: number): number => min + Math.floor(r() * (max - min + 1));
export const chance = (r: Rng, p: number): boolean => r() < p;
export const pick = <T>(r: Rng, list: readonly T[]): T => list[Math.floor(r() * list.length)];

/** Tirage pondéré : `weights` aligné sur `list`. */
export function weighted<T>(r: Rng, list: readonly T[], weights: readonly number[]): T {
  const total = weights.reduce((a, b) => a + b, 0);
  let x = r() * total;
  for (let i = 0; i < list.length; i++) {
    x -= weights[i];
    if (x < 0) return list[i];
  }
  return list[list.length - 1];
}

/** Mélange de Fisher-Yates (copie). */
export function shuffle<T>(r: Rng, list: readonly T[]): T[] {
  const a = list.slice();
  for (let i = a.length - 1; i > 0; i--) {
    const j = Math.floor(r() * (i + 1));
    [a[i], a[j]] = [a[j], a[i]];
  }
  return a;
}

/** Chaîne hexadécimale de `n` caractères (identifiants, empreintes). */
export function hex(r: Rng, n: number): string {
  let s = "";
  while (s.length < n) s += Math.floor(r() * 0x100000000).toString(16).padStart(8, "0");
  return s.slice(0, n);
}

/** Pseudo-SHA-256 stable d'une chaîne (64 hex). Pas cryptographique : démo uniquement. */
export function fakeSha(seed: string): string {
  return hex(mulberry32(hashStr(seed)), 64);
}
