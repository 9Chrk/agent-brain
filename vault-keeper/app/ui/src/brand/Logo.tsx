import { useId } from "react";
import { logoGrid, type LogoGrid } from "./diamond";
import "./logo.css";

/**
 * Logo Vault Keeper en ASCII : diamant taille brillant (couronne large, pavillon en pointe)
 * avec un trou de serrure — le gardien du coffre. Dessin original.
 *
 * Rendu en SVG `<text>` : chaque glyphe est posé sur sa case (x / y explicites), donc la grille
 * reste exacte quelle que soit la police et le logo se met à l'échelle sans flou. Les grilles
 * sont pré-calculées par palier de taille (`logoGrid`) ; sous 28 px, variante dessinée à la main.
 * `mono` : `currentColor` (barre de menus…), sinon la couleur d'accent. Un léger reflet balaie
 * le diamant (transform seulement, coupé si `prefers-reduced-motion`).
 * Le favicon et les icônes d'app restent en image (`src-tauri/icons/`).
 */
export const CELL_W = 6;
export const CELL_H = 10;

interface Run {
  opacity: number;
  text: string;
  x: number[];
  y: number[];
}

/** Regroupe les glyphes par opacité : un seul `<text>` par teinte (x / y par caractère). */
export function logoRuns(grid: LogoGrid): Run[] {
  const runs = new Map<number, Run>();
  grid.cells.forEach((row, r) =>
    row.forEach((cell, c) => {
      if (cell.ch === " ") return;
      const opacity = Math.round((0.42 + 0.58 * cell.shade) * 10) / 10;
      let run = runs.get(opacity);
      if (!run) runs.set(opacity, (run = { opacity, text: "", x: [], y: [] }));
      run.text += cell.ch;
      run.x.push(c * CELL_W + CELL_W / 2);
      run.y.push(r * CELL_H + CELL_H * 0.8);
    }),
  );
  return [...runs.values()].sort((a, b) => a.opacity - b.opacity);
}

const runCache = new Map<LogoGrid, Run[]>();
function cachedRuns(grid: LogoGrid): Run[] {
  let runs = runCache.get(grid);
  if (!runs) runCache.set(grid, (runs = logoRuns(grid)));
  return runs;
}

export function Logo({ size = 24, mono = false, title = "Vault Keeper" }: { size?: number; mono?: boolean; title?: string }) {
  const id = useId().replace(/:/g, "");
  const grid = logoGrid(size);
  const runs = cachedRuns(grid);
  const w = grid.cols * CELL_W, h = grid.rows * CELL_H;
  const glyphs = (fill?: string) =>
    runs.map((run) => (
      <text key={run.opacity} x={run.x.join(" ")} y={run.y.join(" ")} fill={fill} fillOpacity={fill ? 1 : run.opacity}>
        {run.text}
      </text>
    ));
  return (
    <svg
      width={size}
      height={size}
      viewBox={`0 0 ${w} ${h}`}
      role="img"
      aria-label={title}
      className={`logo logo-ascii ${mono ? "logo-mono" : ""} ${grid.cols <= 9 ? "logo-hand" : ""}`}
    >
      <g className="logo-glyphs">{glyphs()}</g>
      {!mono && (
        <>
          <defs>
            <mask id={`m${id}`} maskUnits="userSpaceOnUse" x="0" y="0" width={w} height={h}>
              <g className="logo-glyphs">{glyphs("#fff")}</g>
            </mask>
            <linearGradient id={`g${id}`} x1="0" y1="0" x2="1" y2="0">
              <stop offset="0" stopColor="#fff" stopOpacity="0" />
              <stop offset=".5" stopColor="#fff" stopOpacity=".85" />
              <stop offset="1" stopColor="#fff" stopOpacity="0" />
            </linearGradient>
          </defs>
          <g mask={`url(#m${id})`} aria-hidden="true">
            <rect className="logo-glint" x="0" y="0" width={w * 0.4} height={h} fill={`url(#g${id})`} />
          </g>
        </>
      )}
    </svg>
  );
}
