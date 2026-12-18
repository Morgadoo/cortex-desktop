/**
 * Glass that stays readable over any backdrop (openspec glass-materials, Glassloom's "adaptive
 * foreground"). The window cannot read the pixels behind a surface, but it knows what it painted
 * there: a preset's gradients or the person's picture, under the veil, over the page colour. That
 * backdrop is sampled into a grid of cells about as wide as the blur, once when it or the window's
 * size changes, and each tint (the messages' panel, the composer, the floating surfaces) gets the
 * least opacity at which muted text on it keeps 4.5:1 over the worst cell of its region.
 *
 * The tint is raised rather than the text flipped to the other theme's colours: the text, link,
 * code and chip tokens are held to AA per theme (tokens.test.ts), and a dark-theme region drawn
 * with light-theme text would leave every one of them untested. At 100 % the tint is the theme's
 * own surface, so a floor always exists.
 */

import { contrast, luminance, over, parseColor, type Rgba } from './contrast';
import { type Floors, NO_FLOORS, pageBehind, tintFloor } from './glass-material';

/** A backdrop sampled in cells of `cell` CSS pixels, row by row, from the main column's top left. */
export interface Grid {
  cols: number;
  rows: number;
  cell: number;
  cells: Rgba[];
}

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** About the panel's and the glass's blur radius: what one point under the glass averages. */
export const CELL = 24;

/**
 * A preset backdrop (appearance.ts BACKDROPS) at the centre of every cell: its radial gradients,
 * the first on top as in CSS, each fading linearly from its colour to transparent at its stop,
 * over `bg`. Anything else in the preset (the paper's 6 % grid lines) is left as the page colour.
 */
export function presetGrid(css: string, width: number, height: number, bg: Rgba, cell = CELL): Grid {
  const layers = [...css.matchAll(/radial-gradient\((\d+(?:\.\d+)?)px (\d+(?:\.\d+)?)px at (\d+(?:\.\d+)?)% (\d+(?:\.\d+)?)%, (rgba?\([^)]*\)), transparent (\d+(?:\.\d+)?)%\)/g)]
    .map((m) => ({ rx: Number(m[1]), ry: Number(m[2]), cx: Number(m[3]) / 100, cy: Number(m[4]) / 100, colour: parseColor(m[5]!), stop: Number(m[6]) / 100 }))
    .filter((l) => l.colour)
    .reverse();
  const cols = Math.max(1, Math.ceil(width / cell));
  const rows = Math.max(1, Math.ceil(height / cell));
  const cells: Rgba[] = [];
  for (let r = 0; r < rows; r++) {
    for (let c = 0; c < cols; c++) {
      const x = Math.min(width, (c + 0.5) * cell);
      const y = Math.min(height, (r + 0.5) * cell);
      let px = bg;
      for (const l of layers) {
        const d = Math.hypot((x - l.cx * width) / l.rx, (y - l.cy * height) / l.ry);
        const a = l.colour![3] * Math.max(0, 1 - d / l.stop);
        if (a > 0) px = over([l.colour![0], l.colour![1], l.colour![2], a], px);
      }
      cells.push(px);
    }
  }
  return { cols, rows, cell, cells };
}

/** The part of a picture `cover` shows in a box: its source rectangle. */
export function coverCrop(imageW: number, imageH: number, boxW: number, boxH: number): Rect {
  const scale = Math.max(boxW / imageW, boxH / imageH);
  const w = boxW / scale;
  const h = boxH / scale;
  return { x: (imageW - w) / 2, y: (imageH - h) / 2, w, h };
}

/** A grid from RGBA bytes (a canvas of `cols` × `rows`, one pixel a cell). */
export function gridFromPixels(data: ArrayLike<number>, cols: number, rows: number, cell = CELL): Grid {
  const cells: Rgba[] = [];
  for (let i = 0; i < cols * rows; i++) cells.push([data[i * 4]! / 255, data[i * 4 + 1]! / 255, data[i * 4 + 2]! / 255, 1]);
  return { cols, rows, cell, cells };
}

/** The page colour laid over every cell at `veil` (0 to 1), as `.main.has-backdrop::after` does. */
export function veiled(grid: Grid, bg: Rgba, veil: number): Grid {
  if (veil <= 0) return grid;
  return { ...grid, cells: grid.cells.map((c) => over([bg[0], bg[1], bg[2], veil], c)) };
}

/** The cells a rectangle touches. */
export function cellsIn(grid: Grid, rect: Rect): Rgba[] {
  const c0 = Math.max(0, Math.floor(rect.x / grid.cell));
  const c1 = Math.min(grid.cols - 1, Math.ceil((rect.x + rect.w) / grid.cell) - 1);
  const r0 = Math.max(0, Math.floor(rect.y / grid.cell));
  const r1 = Math.min(grid.rows - 1, Math.ceil((rect.y + rect.h) / grid.cell) - 1);
  const out: Rgba[] = [];
  for (let r = r0; r <= r1; r++) for (let c = c0; c <= c1; c++) out.push(grid.cells[r * grid.cols + c]!);
  return out;
}

/** Fewer colours to test with the same result: the cells deduplicated at 8 bits a channel, as painted. */
function distinct(cells: Rgba[]): Rgba[] {
  const seen = new Map<number, Rgba>();
  for (const c of cells) {
    const key = (Math.round(c[0] * 255) << 16) | (Math.round(c[1] * 255) << 8) | Math.round(c[2] * 255);
    if (!seen.has(key)) seen.set(key, c);
  }
  return [...seen.values()];
}

/** The theme's colours the floors depend on. */
export interface GlassColours {
  bg: Rgba;
  elevated: Rgba;
  input: Rgba;
  bubble: Rgba;
  text: Rgba;
  muted: Rgba;
}

/** Where the messages' panel and the composer sit in the main column, from its size (backdrop-picture-sits.css). */
export function regions(width: number, height: number): { panel: Rect; composer: Rect; all: Rect } {
  const w = Math.min(width, 868);
  const panel = { x: (width - w) / 2, y: 0, w, h: height };
  return { panel, composer: { ...panel, y: Math.max(0, height - 170), h: Math.min(height, 170) }, all: { x: 0, y: 0, w: width, h: height } };
}

/**
 * Each tint's floor over a backdrop: the panel over the picture under it; the composer over the
 * panel at `panelPct`; the floating surfaces over any part of the column, or the page itself.
 */
export function backdropFloors(grid: Grid, width: number, height: number, colours: GlassColours, panelPct: number): Floors {
  const r = regions(width, height);
  const { muted, bg, elevated, input } = colours;
  const underPanel = distinct(cellsIn(grid, r.panel));
  const panel = tintFloor(muted, bg, underPanel);
  const panelAt = Math.max(panelPct, panel) / 100;
  const underComposer = distinct(cellsIn(grid, r.composer)).map((c) => over([bg[0], bg[1], bg[2], panelAt], c));
  const page = pageBehind(bg, colours.bubble, colours.text);
  return {
    panel,
    input: tintFloor(muted, input, [...underComposer, ...page]),
    float: tintFloor(muted, elevated, [...distinct(cellsIn(grid, r.all)), ...page]),
  };
}

/** The floors with no picture: the page's own colours behind the glass. */
export function pageFloors(colours: GlassColours): Floors {
  const page = pageBehind(colours.bg, colours.bubble, colours.text);
  return { ...NO_FLOORS, input: tintFloor(colours.muted, colours.input, page), float: tintFloor(colours.muted, colours.elevated, page) };
}

/** The worst contrast of muted text on a tint at `pct` over `behind`: the report's number. */
export function worstContrast(fg: Rgba, tint: Rgba, pct: number, behind: readonly Rgba[]): number {
  let worst = Infinity;
  for (const b of behind) worst = Math.min(worst, contrast(fg, over([tint[0], tint[1], tint[2], pct / 100], b)));
  return Math.round(worst * 100) / 100;
}

/** The darkest and the brightest cell, for a short description of a backdrop. */
export function luminanceRange(cells: readonly Rgba[]): [number, number] {
  let lo = 1;
  let hi = 0;
  for (const c of cells) {
    const l = luminance(c);
    lo = Math.min(lo, l);
    hi = Math.max(hi, l);
  }
  return [lo, hi];
}
