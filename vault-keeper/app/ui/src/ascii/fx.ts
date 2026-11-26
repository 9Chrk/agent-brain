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

const gauss = (x: number) => Math.exp(-x * x);

export interface FxCell {
  /** Luminosité ajoutée (0..~1.5). */
  v: number;
  /** Énergie : pilote la couleur chaude (0..1). */
  e: number;
  /** Afficher un glyphe alien à la place de la rampe. */
  alien: boolean;
}

/**
 * Effet en un point (centre de case) au temps t.
 * `col`/`row` servent seulement aux tirages pseudo-aléatoires stables.
 */
export function fxAt(px: number, py: number, col: number, row: number, t: number, fx: Fx): FxCell {
  let v = 0;
  let e = 0;
  let churn = 0;

  // 1. sillage : chaque point s'élargit en vieillissant → un V derrière le curseur,
  //    avec des bords plus vifs que le cœur (vagues d'étrave).
  for (let i = 0; i < fx.trail.length; i++) {
    const p = fx.trail[i];
    const a = t - p.t;
    if (a < 0 || a > TRAIL_LIFE) continue;
    const r = 14 + a * 95;
    const dx = px - p.x, dy = (py - p.y) * 1.25;
    if (Math.abs(dx) > r * 2.2 || Math.abs(dy) > r * 2.2) continue;
    const d = Math.hypot(dx, dy);
    const life = 1 - a / TRAIL_LIFE;
    const s = life * life;
    const core = gauss(d / (r * 0.55)) * 0.35;
    const edge = gauss((d - r * 0.75) / (r * 0.28)) * 0.75;
    const c = (core + edge) * s;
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
        const d = Math.hypot(dx, dy * 1.2);
        c = (gauss((d - R) / 20) + 0.45 * gauss((d - R * 0.62) / 14)) * Math.pow(k, 1.5);
        break;
      }
      case "drop": {
        // anneau qui se referme sur le point de dépôt (les glyphes « tombent » dedans)
        const R = k * 640;
        const d = Math.hypot(dx, dy * 1.2);
        c = gauss((d - R) / 26) * (0.4 + 0.6 * (1 - k)) + gauss(d / 40) * (1 - k) * 0.8;
        break;
      }
      case "bloom": {
        // losange qui s'ouvre (métrique L1 étirée) : la signature « diamant »
        const R = a * 430;
        const d = Math.abs(dx) * 0.8 + Math.abs(dy) * 1.5;
        c = (gauss((d - R) / 18) + 0.5 * gauss((d - R * 0.7) / 12) + 0.25 * gauss((d - R * 0.45) / 10)) * k;
        break;
      }
      case "error": {
        const d = Math.hypot(dx, dy);
        c = gauss((d - a * 900) / 60) * k * 0.8;
        churn += c * 2;
        break;
      }
    }
    v += c;
    e += c;
    churn += c * 0.6;
  }

  // 3. aura du bouton survolé : les glyphes se rangent autour de son contour
  if (fx.focus) {
    const f = fx.focus;
    const ox = Math.max(f.x0 - px, 0, px - f.x1);
    const oy = Math.max(f.y0 - py, 0, py - f.y1);
    const out = Math.hypot(ox, oy);
    if (out < 60) {
      const grow = Math.min(1, (t - f.t) / 0.28);
      const inside = out === 0;
      const c = inside ? 0.06 : gauss(out / 16) * 0.95 * grow + gauss(out / 42) * 0.25 * grow;
      v += c;
      e += c;
      churn += inside ? 0 : c;
    }
  }

  // 4. balayage de navigation : une bande lumineuse traverse l'écran
  const sa = t - fx.sweepAt;
  if (sa >= 0 && sa < 0.75 && fx.w > 0) {
    const X = (sa / 0.75) * (fx.w + 240) - 120;
    const c = gauss((px - X) / 46) * 0.9 * (1 - sa / 0.9);
    v += c;
    e += c;
    churn += c;
  }

  // 5. flux de données LLM : quelques lignes portent une comète qui défile
  if (fx.stream > 0) {
    const lane = hash2(row, 17);
    if (lane < Math.min(0.08 + fx.stream * 0.05, 0.28)) {
      const speed = 160 + lane * 900 + fx.stream * 90;
      const span = fx.w + 300;
      const head = ((t * speed + hash2(row, 3) * span) % span) - 150;
      const behind = head - px;
      if (behind >= 0 && behind < 220) {
        const c = Math.pow(1 - behind / 220, 2) * 0.9;
        v += c;
        e += c * (behind < 18 ? 1.2 : 0.5);
        churn += behind < 30 ? c : 0;
      }
    }
  }

  // 6. scintillement alien rare : un tronçon de ligne se change en glyphes étrangers
  const tick = Math.floor(t * 6);
  if (hash2(row, tick, 91) > 0.9993) {
    const start = hash2(row, tick, 5) * 200;
    if (col > start && col < start + 6 + hash2(row, tick, 7) * 30) {
      v += 0.5;
      e += 0.6;
      churn += 1;
    }
  }

  const alien = churn > 0.32 && hash2(col, row, Math.floor(t * 9)) < Math.min(0.85, churn);
  return { v, e: Math.min(1, e), alien };
}

export function alienGlyph(col: number, row: number, t: number): string {
  return ALIEN[Math.floor(hash2(col, row, Math.floor(t * 12) + 3) * ALIEN.length) % ALIEN.length];
}

/** Ajoute un point de sillage (au plus un tous les 6 px), retire les points expirés. */
export function pushTrail(trail: TrailPoint[], x: number, y: number, t: number, max = 48): TrailPoint[] {
  const last = trail[trail.length - 1];
  const out = trail.filter((p) => t - p.t <= TRAIL_LIFE);
  if (!last || Math.hypot(x - last.x, y - last.y) >= 6) out.push({ x, y, t });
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
