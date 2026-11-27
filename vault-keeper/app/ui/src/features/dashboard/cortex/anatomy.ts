// Anatomie du « Cortex » : fonctions pures (aucun three.js, aucun DOM), testées dans anatomy.test.ts.
// Porté de la maquette `obsidian_cortex.html` fournie par l'utilisateur.
// Repère : x = gauche/droite (hémisphères), y = haut, z = avant.

export type Rng = () => number;

/** Générateur déterministe (mulberry32). */
export function mulberry32(seed: number): Rng {
  let a = seed >>> 0;
  return () => {
    a |= 0;
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

export const lerp = (a: number, b: number, t: number) => a + t * (b - a);
export const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v));
export const smoothstep = (e0: number, e1: number, x: number) => {
  const t = clamp((x - e0) / (e1 - e0), 0, 1);
  return t * t * (3 - 2 * t);
};

// --- Bruit de Perlin 3D (table de permutation fixe) ---
const PERM = new Uint8Array(512);
const GRAD3 = [
  [1, 1, 0], [-1, 1, 0], [1, -1, 0], [-1, -1, 0],
  [1, 0, 1], [-1, 0, 1], [1, 0, -1], [-1, 0, -1],
  [0, 1, 1], [0, -1, 1], [0, 1, -1], [0, -1, -1],
];
{
  const r = mulberry32(20261126);
  const p = new Uint8Array(256);
  for (let i = 0; i < 256; i++) p[i] = i;
  for (let i = 255; i > 0; i--) {
    const j = Math.floor(r() * (i + 1));
    [p[i], p[j]] = [p[j], p[i]];
  }
  for (let i = 0; i < 512; i++) PERM[i] = p[i & 255];
}
const fade = (t: number) => t * t * t * (t * (t * 6 - 15) + 10);
const dot3 = (g: number[], x: number, y: number, z: number) => g[0] * x + g[1] * y + g[2] * z;

export function noise3D(x: number, y: number, z: number): number {
  const X = Math.floor(x) & 255;
  const Y = Math.floor(y) & 255;
  const Z = Math.floor(z) & 255;
  const xf = x - Math.floor(x);
  const yf = y - Math.floor(y);
  const zf = z - Math.floor(z);
  const u = fade(xf);
  const v = fade(yf);
  const w = fade(zf);
  const A = PERM[X] + Y, AA = PERM[A] + Z, AB = PERM[A + 1] + Z;
  const B = PERM[X + 1] + Y, BA = PERM[B] + Z, BB = PERM[B + 1] + Z;
  const x00 = lerp(dot3(GRAD3[PERM[AA] % 12], xf, yf, zf), dot3(GRAD3[PERM[BA] % 12], xf - 1, yf, zf), u);
  const x10 = lerp(dot3(GRAD3[PERM[AB] % 12], xf, yf - 1, zf), dot3(GRAD3[PERM[BB] % 12], xf - 1, yf - 1, zf), u);
  const x01 = lerp(dot3(GRAD3[PERM[AA + 1] % 12], xf, yf, zf - 1), dot3(GRAD3[PERM[BA + 1] % 12], xf - 1, yf, zf - 1), u);
  const x11 = lerp(dot3(GRAD3[PERM[AB + 1] % 12], xf, yf - 1, zf - 1), dot3(GRAD3[PERM[BB + 1] % 12], xf - 1, yf - 1, zf - 1), u);
  return lerp(lerp(x00, x10, v), lerp(x01, x11, v), w);
}

/** Bruit ridgé multi-octaves à domaine distordu : gyri arrondis, sillons nets. 0..1. */
export function corticalFold(x: number, y: number, z: number): number {
  const wx = noise3D(x * 1.55 + 3.1, y * 1.55 - 2.2, z * 1.55 + 4.0) * 0.48;
  const wy = noise3D(x * 1.55 - 4.3, y * 1.55 + 5.1, z * 1.55 - 1.7) * 0.48;
  const wz = noise3D(x * 1.55 + 1.8, y * 1.55 + 2.9, z * 1.55 + 6.4) * 0.48;
  const px = x + wx;
  const py = y + wy;
  const pz = z + wz;
  const g1 = Math.pow(clamp(1 - Math.abs(noise3D(px * 3.05, py * 3.05, pz * 3.05)), 0, 1), 2.1);
  const g2 = Math.pow(clamp(1 - Math.abs(noise3D(px * 5.6 + 8.7, py * 5.6 - 5.4, pz * 5.6 + 3.2)), 0, 1), 1.8);
  const r3 = noise3D(px * 9.2, py * 9.2, pz * 9.2) * 0.5 + 0.5;
  return clamp(g1 * 0.66 + g2 * 0.26 + r3 * 0.08, 0, 1);
}

export interface SurfacePoint {
  x: number;
  y: number;
  z: number;
  nx: number;
  ny: number;
  nz: number;
  fold: number;
}

/** Point de l'hémisphère (`side` −1 gauche, +1 droite) pour une direction unitaire (ux, uy, uz). */
export function evaluateHemisphere(side: number, ux: number, uy: number, uz: number, applyFolds = true): SurfacePoint & { sylvian: number } {
  const lateralVal = ux * side;
  const mx = lateralVal < 0 ? lateralVal * 0.11 : Math.pow(lateralVal, 0.86) * 0.95; // face médiale aplatie
  let x = side * (mx * 0.89 + 0.14);
  let y = uy * 0.94;
  let z = uz * 1.48;
  const dome = Math.max(0, 1 - z * z * 0.2);
  if (y > 0) y *= 0.92 + 0.17 * dome;
  if (z > 0.15) {
    const frontT = Math.min(1, (z - 0.15) / 1.35);
    x *= 1 - 0.25 * Math.pow(frontT, 1.55);
    if (y < -0.08) y += 0.24 * frontT * Math.min(1, (-y - 0.08) / 0.82);
  }
  if (z < -0.42) {
    const occT = Math.min(1, (-z - 0.42) / 1.08);
    x *= 1 - 0.28 * Math.pow(occT, 1.42);
    if (y < 0.1) y += Math.pow(occT, 1.08) * Math.max(0, 0.18 - y) * 0.58;
  }
  // lobe temporal
  const tempLat = Math.max(0, (lateralVal - 0.16) / 0.84);
  const temporalBulge = tempLat * Math.exp(-Math.pow((uy + 0.35) / 0.35, 2)) * Math.exp(-Math.pow((uz - 0.05) / 0.56, 2));
  x += side * temporalBulge * 0.25;
  y -= temporalBulge * 0.24;
  z += temporalBulge * 0.15;
  // scissure de Sylvius
  const sylvianLineY = -0.13 - uz * 0.24;
  const sylvian =
    Math.exp(-Math.pow(Math.abs(uy - sylvianLineY) / 0.075, 2)) * Math.max(0, (lateralVal - 0.3) / 0.7) * Math.exp(-Math.pow((uz - 0.12) / 0.55, 2));
  const baseMask = Math.max(0, (-uy - 0.36) / 0.64) * Math.exp(-(mx * mx * 2.2 + uz * uz * 2.0));
  y += baseMask * 0.25;

  let fold = 0.55;
  const cx = x - side * 0.24;
  const len = Math.hypot(cx, y, z) || 1;
  if (applyFolds) {
    const medialDamp = lateralVal < -0.05 ? 0.4 : 1;
    fold = clamp(corticalFold(x * 1.18 + side * 0.12, y * 1.18, z * 1.18) - sylvian * 0.62, 0, 1);
    const disp = (fold - 0.44) * 0.092 * medialDamp - sylvian * 0.088;
    x += (cx / len) * disp;
    y += (y / len) * disp;
    z += (z / len) * disp;
  } else {
    x -= (cx / len) * sylvian * 0.05;
    y -= (y / len) * sylvian * 0.05;
  }
  // scissure interhémisphérique garantie
  x = side > 0 ? Math.max(0.044, x) : Math.min(-0.044, x);
  const nx = x - side * 0.28;
  const ny = y - 0.02;
  const nz = z * 0.68;
  const nLen = Math.hypot(nx, ny, nz) || 1;
  return { x, y, z, nx: nx / nLen, ny: ny / nLen, nz: nz / nLen, fold, sylvian };
}

/** Cervelet bi-lobé à folia horizontales. */
export function evaluateCerebellum(ux: number, uy: number, uz: number, applyFolia = true): SurfacePoint {
  let x = ux * 0.72;
  let y = uy * 0.39;
  let z = uz * 0.43;
  const vermisDip = Math.exp(-Math.pow(ux / 0.22, 2)) * 0.14;
  y -= vermisDip * (uy > 0 ? 0.38 : -0.32);
  z += vermisDip * (uz < 0 ? 0.48 : 0);
  const lobeBulge = Math.exp(-Math.pow((Math.abs(ux) - 0.56) / 0.34, 2));
  y *= 0.92 + 0.2 * lobeBulge;
  z *= 0.92 + 0.18 * lobeBulge;
  let folia = 0.55;
  if (applyFolia) {
    const warp = noise3D(x * 3, y * 3, z * 3) * 0.1;
    folia = Math.sin((y + warp * 0.22) * 52 + Math.abs(x) * 4.5) * 0.5 + 0.5;
    const disp = (folia - 0.5) * 0.022;
    const l = Math.hypot(x, y, z) || 1;
    x += (x / l) * disp;
    y += (y / l) * disp;
    z += (z / l) * disp;
  }
  const l = Math.hypot(x, y, z) || 1;
  return { x, y: y - 0.71, z: z - 0.8, nx: x / l, ny: y / l, nz: z / l, fold: 0.26 + folia * 0.74 };
}

/** Tronc cérébral (t : 0 = bas, 1 = haut). */
export function evaluateBrainstem(t: number, angle: number, radialScale = 1, applyFibers = true): SurfacePoint {
  const ponsBulge = Math.exp(-Math.pow((t - 0.68) / 0.16, 2));
  const medullaBulge = Math.exp(-Math.pow((t - 0.33) / 0.15, 2));
  const topFlare = Math.pow(Math.max(0, t - 0.76) / 0.24, 1.5) * 0.32;
  const baseRadius = lerp(0.125, 0.215, t) * (1 + ponsBulge * 0.36 + medullaBulge * 0.12 + topFlare);
  const fiber = applyFibers ? Math.sin(angle * 14 + t * 2.5) * 0.5 + 0.5 : 0.5;
  const r = baseRadius * radialScale * (1 + (fiber - 0.5) * 0.04);
  const cx = Math.cos(angle);
  const cz = Math.sin(angle);
  const x = cx * r * 1.08;
  let z = cz * r;
  if (cz > 0) z += ponsBulge * 0.085 * cz * radialScale;
  const curveZ = -0.24 - (1 - t) * 0.16 + ponsBulge * 0.045;
  return { x, y: -1.72 + t * 1.44, z: z + curveZ, nx: cx, ny: 0, nz: cz, fold: 0.38 + fiber * 0.52 };
}

export type Part = "cortex" | "cerebellum" | "brainstem";
export type Vec3 = { x: number; y: number; z: number };

/** Projette une direction sur le manteau cortical (ou le cervelet / le tronc). */
export function projectDirection(dir: readonly [number, number, number], sideHint: number, part: Part = "cortex", radial = 0.96): Vec3 {
  const l = Math.hypot(dir[0], dir[1], dir[2]) || 1;
  const vx = dir[0] / l;
  const vy = dir[1] / l;
  const vz = dir[2] / l;
  if (part === "cerebellum") {
    const p = evaluateCerebellum(vx, vy, vz, false);
    return { x: p.x * radial, y: -0.71 + (p.y + 0.71) * radial, z: -0.8 + (p.z + 0.8) * radial };
  }
  if (part === "brainstem") {
    const p = evaluateBrainstem(clamp(0.45 + (vy + 0.5) * 0.45, 0.14, 0.88), Math.atan2(vz, vx), radial, false);
    return { x: p.x, y: p.y, z: p.z };
  }
  const side = sideHint !== 0 ? sideHint : vx >= 0 ? 1 : -1;
  const p = evaluateHemisphere(side, vx, vy, vz, false);
  const cx = side * 0.46;
  let x = cx + (p.x - cx) * radial;
  x = side > 0 ? Math.max(0.08, x) : Math.min(-0.08, x);
  return { x, y: 0.04 + (p.y - 0.04) * radial, z: -0.02 + (p.z + 0.02) * radial };
}

export interface DustCloud {
  count: number;
  positions: Float32Array;
  normals: Float32Array;
  folds: Float32Array;
  sizes: Float32Array;
  rands: Float32Array;
  /** 0 = cortex, 1 = cervelet / tronc, 2 = corps calleux */
  kinds: Float32Array;
}

/** Nuage pointilliste du cerveau (~15 000 points), déterministe. `scale` réduit le nombre de points. */
export function buildDust(seed = 20261126, scale = 1): DustCloud {
  const rng = mulberry32(seed);
  const HEMI = Math.round(5900 * scale);
  const CEREB = Math.round(1700 * scale);
  const STEM = Math.round(850 * scale);
  const CALLOSUM = Math.round(650 * scale);
  const TOTAL = HEMI * 2 + CEREB + STEM + CALLOSUM;
  const positions = new Float32Array(TOTAL * 3);
  const normals = new Float32Array(TOTAL * 3);
  const folds = new Float32Array(TOTAL);
  const sizes = new Float32Array(TOTAL);
  const rands = new Float32Array(TOTAL);
  const kinds = new Float32Array(TOTAL);
  let n = 0;
  const push = (x: number, y: number, z: number, nx: number, ny: number, nz: number, fold: number, size: number, kind: number) => {
    const i3 = n * 3;
    positions[i3] = x;
    positions[i3 + 1] = y;
    positions[i3 + 2] = z;
    normals[i3] = nx;
    normals[i3 + 1] = ny;
    normals[i3 + 2] = nz;
    folds[n] = fold;
    sizes[n] = size;
    rands[n] = rng();
    kinds[n] = kind;
    n++;
  };
  const sphere = () => {
    const u = rng() * 2 - 1;
    const th = rng() * Math.PI * 2;
    const s = Math.sqrt(1 - u * u);
    return [s * Math.cos(th), u, s * Math.sin(th)] as const;
  };
  for (const side of [-1, 1]) {
    const cx = side * 0.46;
    for (let count = 0, safety = 0; count < HEMI && safety < HEMI * 10; safety++) {
      const [ux, uy, uz] = sphere();
      const p = evaluateHemisphere(side, ux, uy, uz, true);
      if (rng() > 0.16 + 0.84 * smoothstep(0.14, 0.78, p.fold)) continue; // gyri plus denses que les sillons
      const shell = 0.925 + Math.pow(rng(), 0.55) * 0.085;
      let x = cx + (p.x - cx) * shell;
      x = side > 0 ? Math.max(0.044, x) : Math.min(-0.044, x);
      push(x, 0.04 + (p.y - 0.04) * shell, -0.02 + (p.z + 0.02) * shell, p.nx, p.ny, p.nz, p.fold, 1.55 + p.fold * 1.45 + rng() * 0.55, 0);
      count++;
    }
  }
  for (let count = 0, safety = 0; count < CEREB && safety < CEREB * 8; safety++) {
    const [ux, uy, uz] = sphere();
    const p = evaluateCerebellum(ux, uy, uz, true);
    if (rng() > 0.24 + 0.76 * smoothstep(0.22, 0.82, p.fold)) continue;
    const shell = 0.92 + rng() * 0.09;
    push(p.x * shell, -0.71 + (p.y + 0.71) * shell, -0.8 + (p.z + 0.8) * shell, p.nx, p.ny, p.nz, p.fold, 1.4 + p.fold * 1.2 + rng() * 0.45, 1);
    count++;
  }
  for (let i = 0; i < STEM; i++) {
    const t = Math.pow(rng(), 0.92);
    const p = evaluateBrainstem(t, rng() * Math.PI * 2, 0.9 + rng() * 0.12, true);
    push(p.x, p.y, p.z, p.nx, p.ny, p.nz, p.fold * (0.45 + 0.55 * t), 1.35 + p.fold * 1.1 + rng() * 0.4, 1);
  }
  for (let i = 0; i < CALLOSUM; i++) {
    const t = rng();
    const z = lerp(-0.68, 0.76, t);
    const archY = 0.1 + Math.sin(t * Math.PI) * 0.22 + (rng() - 0.5) * 0.08;
    const x = (rng() * 2 - 1) * (0.28 + Math.sin(t * Math.PI) * 0.14);
    push(x, archY - x * x * 0.35, z, 0, 1, 0, 0.45, 1.35 + rng() * 0.8, 2);
  }
  return {
    count: n,
    positions: positions.subarray(0, n * 3),
    normals: normals.subarray(0, n * 3),
    folds: folds.subarray(0, n),
    sizes: sizes.subarray(0, n),
    rands: rands.subarray(0, n),
    kinds: kinds.subarray(0, n),
  };
}
