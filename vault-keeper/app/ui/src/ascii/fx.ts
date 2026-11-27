// Effets réactifs du fond ASCII : fonctions PURES (aucun DOM), en coordonnées pixels.
// Sillage sous la souris, ondes au clic, aura des boutons survolés, balayage de navigation,
// éclosion en losange (job appliqué), chute vers la zone de dépôt, flux de données LLM,
// scintillements « alien » rares. Le Worker appelle `fxAt` pour chaque case.
// Recette : docs/extending/ascii.md

/** Glyphes « alien » (choisis pour exister dans les polices système courantes). */
export const ALIEN = "◇◆◈∴∵⋄×+⁘⁙⌖※";

export interface TrailPoint {
  x: number;
  y: number;
  /** secondes (horloge du Worker) */
  t: number;
}

export type RippleKind = "click" | "drop" | "bloom" | "error";

export interface Ripple {
  x: number;
  y: number;
  t: number;
  kind: RippleKind;
}

export interface Fx {
  /** Largeur / hauteur de la zone (px). */
  w: number;
  h: number;
  trail: TrailPoint[];
  ripples: Ripple[];
  /** Rectangle survolé (bouton, carte…) et instant d'entrée. */
  focus: { x0: number; y0: number; x1: number; y1: number; t: number } | null;
  /** Début du dernier balayage de navigation (s), ou -1e9. */
  sweepAt: number;
  /** Flux LLM : 0 = aucun, 1+ = débit croissant. */
  stream: number;
}

export const EMPTY_FX: Fx = { w: 0, h: 0, trail: [], ripples: [], focus: null, sweepAt: -1e9, stream: 0 };

export const TRAIL_LIFE = 1.4;
export const LIFE: Record<RippleKind, number> = { click: 1.3, drop: 1.6, bloom: 2.2, error: 0.9 };

export function hash2(a: number, b: number, c = 0): number {
  let h = (a * 374761393 + b * 668265263 + c * 1442695041) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967295;
}

/** exp(-x²), nulle au-delà de 3 σ (évite un `exp` inutile pour la majorité des cases). */
const gauss = (x: number) => (x > 3 || x < -3 ? 0 : Math.exp(-x * x));

export interface FxCell {
  /** Luminosité ajoutée (0..~1). */
  v: number;
  /** Énergie : pilote la couleur chaude (0..1). */
  e: number;
  /** Afficher un glyphe alien à la place de la rampe. */
  alien: boolean;
}

/** Gain global des effets : le fond reste un décor (lot B2 : effets gardés mais plus fins). */
export const FX_GAIN = 0.7;

/**
 * Effet en un point (centre de case) au temps t.
 * `col`/`row` servent seulement aux tirages pseudo-aléatoires stables.
 * `out` : objet réutilisé par le Worker (aucune allocation par case).
 * Chaque effet rejette d'abord la case par un test de boîte / distance au carré, avant tout
 * `sqrt` ou `exp` : la plupart des cases sortent en quelques comparaisons.
 */
export function fxAt(px: number, py: number, col: number, row: number, t: number, fx: Fx, out: FxCell = { v: 0, e: 0, alien: false }): FxCell {
  let v = 0;
  let e = 0;
  let churn = 0;

  // 1. sillage : chaque point s'élargit en vieillissant → un V fin derrière le curseur,
  //    bords plus vifs que le cœur (vagues d'étrave).
  for (let i = 0; i < fx.trail.length; i++) {
    const p = fx.trail[i];
    const a = t - p.t;
    if (a < 0 || a > TRAIL_LIFE) continue;
    const r = 10 + a * 70;
    const dx = px - p.x, dy = (py - p.y) * 1.25;
    const lim = r * 1.8;
    if (dx > lim || dx < -lim || dy > lim || dy < -lim) continue;
    const d = Math.sqrt(dx * dx + dy * dy);
    const life = 1 - a / TRAIL_LIFE;
    const c = (gauss(d / (r * 0.5)) * 0.22 + gauss((d - r * 0.75) / (r * 0.22)) * 0.6) * life * life;
    v += c;
    e += c * 1.1;
    churn += c;
  }

  // 2. ondes
  for (let i = 0; i < fx.ripples.length; i++) {
    const rp = fx.ripples[i];
    const life = LIFE[rp.kind];
    const a = t - rp.t;
    if (a < 0 || a > life) continue;
    const k = 1 - a / life;
    const dx = px - rp.x, dy = py - rp.y;
    let c = 0;
    switch (rp.kind) {
      case "click": {
        const R = a * 520;
        const d2 = dx * dx + dy * dy * 1.44;
        const hi = R + 50, lo = R * 0.62 - 36;
        if (d2 > hi * hi || (lo > 0 && d2 < lo * lo)) continue;
        const d = Math.sqrt(d2);
        c = (gauss((d - R) / 16) + 0.4 * gauss((d - R * 0.62) / 12)) * Math.pow(k, 1.5);
        break;
      }
      case "drop": {
        // anneau qui se referme sur le point de dépôt (les glyphes « tombent » dedans)
        const R = k * 640;
        const d2 = dx * dx + dy * dy * 1.44;
        const hi = R + 70, lo = R - 70;
        if (d2 > hi * hi && d2 > 120 * 120) continue;
        if (lo > 120 && d2 < lo * lo) continue;
        const d = Math.sqrt(d2);
        c = gauss((d - R) / 22) * (0.4 + 0.6 * (1 - k)) + gauss(d / 40) * (1 - k) * 0.7;
        break;
      }
      case "bloom": {
        // losange qui s'ouvre (métrique L1 étirée) : la signature « diamant »
        const R = a * 430;
        const d = Math.abs(dx) * 0.8 + Math.abs(dy) * 1.5;
        if (d > R + 50 || d < R * 0.45 - 30) continue;
        c = (gauss((d - R) / 15) + 0.45 * gauss((d - R * 0.7) / 10) + 0.2 * gauss((d - R * 0.45) / 9)) * k;
        break;
      }
      case "error": {
        const R = a * 900;
        const d2 = dx * dx + dy * dy;
        const hi = R + 170, lo = R - 170;
        if (d2 > hi * hi || (lo > 0 && d2 < lo * lo)) continue;
        c = gauss((Math.sqrt(d2) - R) / 55) * k * 0.7;
        churn += c * 2;
        break;
      }
    }
    v += c;
    e += c;
    churn += c * 0.6;
  }

  // 3. aura du bouton survolé : un liseré fin de glyphes autour du contour
  if (fx.focus) {
    const f = fx.focus;
    const ox = Math.max(f.x0 - px, 0, px - f.x1);
    const oy = Math.max(f.y0 - py, 0, py - f.y1);
    if (ox < 40 && oy < 40) {
      const o = Math.sqrt(ox * ox + oy * oy);
      if (o < 40) {
        const grow = Math.min(1, (t - f.t) / 0.28);
        const inside = o === 0;
        const c = inside ? 0.04 : (gauss(o / 10) * 0.6 + gauss(o / 26) * 0.15) * grow;
        v += c;
        e += c;
        churn += inside ? 0 : c;
      }
    }
  }

  // 4. balayage de navigation : une bande fine traverse l'écran
  const sa = t - fx.sweepAt;
  if (sa >= 0 && sa < 0.75 && fx.w > 0) {
    const X = (sa / 0.75) * (fx.w + 240) - 120;
    const c = gauss((px - X) / 32) * 0.6 * (1 - sa / 0.9);
    v += c;
    e += c;
    churn += c;
  }

  // 5. flux de données LLM : quelques lignes portent une comète qui défile
  if (fx.stream > 0) {
    const lane = hash2(row, 17);
    if (lane < Math.min(0.06 + fx.stream * 0.04, 0.22)) {
      const speed = 160 + lane * 900 + fx.stream * 90;
      const span = fx.w + 300;
      const head = ((t * speed + hash2(row, 3) * span) % span) - 150;
      const behind = head - px;
      if (behind >= 0 && behind < 180) {
        const c = (1 - behind / 180) * (1 - behind / 180) * 0.7;
        v += c;
        e += c * (behind < 18 ? 1.2 : 0.5);
        churn += behind < 30 ? c : 0;
      }
    }
  }

  // 6. scintillement alien rare : un tronçon de ligne se change en glyphes étrangers
  const tick = Math.floor(t * 6);
  if (hash2(row, tick, 91) > 0.9995) {
    const start = hash2(row, tick, 5) * 200;
    if (col > start && col < start + 6 + hash2(row, tick, 7) * 24) {
      v += 0.4;
      e += 0.5;
      churn += 1;
    }
  }

  out.v = v * FX_GAIN;
  out.e = Math.min(1, e * FX_GAIN);
  out.alien = churn > 0.32 && hash2(col, row, Math.floor(t * 9)) < Math.min(0.7, churn);
  return out;
}

export function alienGlyph(col: number, row: number, t: number): string {
  return ALIEN[Math.floor(hash2(col, row, Math.floor(t * 12) + 3) * ALIEN.length) % ALIEN.length];
}

/** Ajoute un point de sillage (au plus un tous les 6 px), retire les points expirés. */
export function pushTrail(trail: TrailPoint[], x: number, y: number, t: number, max = 48): TrailPoint[] {
  const last = trail[trail.length - 1];
  const out = trail.filter((p) => t - p.t <= TRAIL_LIFE);
  if (!last || (x - last.x) * (x - last.x) + (y - last.y) * (y - last.y) >= 36) out.push({ x, y, t });
  return out.length > max ? out.slice(out.length - max) : out;
}

export function pruneRipples(r: Ripple[], t: number): Ripple[] {
  return r.filter((x) => t - x.t <= LIFE[x.kind]);
}

/** Un effet est-il encore visible ? (sinon le Worker peut s'endormir en mode figé) */
export function fxActive(fx: Fx, t: number): boolean {
  return (
    fx.trail.some((p) => t - p.t <= TRAIL_LIFE) ||
    fx.ripples.some((r) => t - r.t <= LIFE[r.kind]) ||
    fx.focus !== null ||
    t - fx.sweepAt < 0.75 ||
    fx.stream > 0
  );
}
