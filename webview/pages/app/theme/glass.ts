/**
 * Puts the glass settings on the page (openspec glass-materials): the material's levels with each
 * tint raised to its contrast floor over the backdrop (glass-material.ts, glass-backdrop.ts), the
 * "less transparency" state, and a softer glass while the window is in the background.
 *
 * The floors are measured once when the theme, the palette, the backdrop or the window's size
 * changes, never per frame: a preset is evaluated in place; a picture is decoded once and shrunk
 * to one pixel per cell on a canvas, in halving steps so a cell is close to the average the blur
 * shows rather than one sampled pixel.
 */

import { onWindowFocus } from '../../../shared/tauri';
import { perfOn } from '../core/perf';
import { parseColor, type Rgba } from './contrast';
import { backdropFloors, CELL, coverCrop, type GlassColours, type Grid, gridFromPixels, pageFloors, presetGrid, regions, veiled, cellsIn, worstContrast } from './glass-backdrop';
import { type Floors, glassLevels, glassMaterialPref, NO_FLOORS, REDUCE_TRANSPARENCY_QUERY, reduceTransparencyPref, storedIntensity, transparencyReduced, applyGlassLevels, withFloors, pageBehind } from './glass-material';
import { textPref } from '../core/prefs';

const BACKDROP_IMAGE = textPref('cortex.backdropImage');

/** What appearance.ts knows of the look (it calls `refreshGlass` with it, so this module does not import it). */
export interface GlassInput {
  /** `glass` or `solid`. */
  material: string;
  /** The backdrop's id: `none`, a preset or `custom`. */
  backdrop: string;
  /** A preset's CSS (empty for none and a picture). */
  backdropCss: string;
  /** How much the page colour covers a picture, 0 to 0.95. */
  veil: number;
}

let input: GlassInput = { material: 'glass', backdrop: 'none', backdropCss: '', veil: 0 };

/** The theme's colours, read from the page (tokens.css and appearance.ts); null if one does not parse. */
function colours(root: HTMLElement): GlassColours | null {
  const style = getComputedStyle(root);
  const read = (name: string) => parseColor(style.getPropertyValue(name));
  const c = { bg: read('--bg'), elevated: read('--bg-elevated'), input: read('--bg-input'), bubble: read('--bg-bubble'), text: read('--text'), muted: read('--text-muted') };
  if (Object.values(c).some((v) => !v)) return null;
  // The page's own colours are opaque; a translucent bubble or surface is laid over the page.
  return c as GlassColours;
}

/** The decoded picture, kept while it is the backdrop. */
let picture: { key: string; image: HTMLImageElement } | null = null;
let loading: string | null = null;

function pictureKey(data: string): string {
  return `${data.length}:${data.slice(-64)}`;
}

/** The picture shrunk to one pixel per cell of a `width` × `height` box, as `cover` shows it. */
function pictureGrid(image: HTMLImageElement, width: number, height: number): Grid | null {
  const cols = Math.max(1, Math.ceil(width / CELL));
  const rows = Math.max(1, Math.ceil(height / CELL));
  const crop = coverCrop(image.naturalWidth, image.naturalHeight, width, height);
  let source: CanvasImageSource = image;
  let sx = crop.x;
  let sy = crop.y;
  let sw = crop.w;
  let sh = crop.h;
  // Halve until one step from the cells, so each cell averages its area.
  while (sw / 2 > cols && sh / 2 > rows) {
    const step = document.createElement('canvas');
    step.width = Math.ceil(sw / 2);
    step.height = Math.ceil(sh / 2);
    const ctx = step.getContext('2d');
    if (!ctx) return null;
    ctx.drawImage(source, sx, sy, sw, sh, 0, 0, step.width, step.height);
    source = step;
    sx = 0;
    sy = 0;
    sw = step.width;
    sh = step.height;
  }
  const canvas = document.createElement('canvas');
  canvas.width = cols;
  canvas.height = rows;
  const ctx = canvas.getContext('2d', { willReadFrequently: true });
  if (!ctx) return null;
  ctx.drawImage(source, sx, sy, sw, sh, 0, 0, cols, rows);
  return gridFromPixels(ctx.getImageData(0, 0, cols, rows).data, cols, rows);
}

/** The backdrop behind the main column as a grid, veil included; null for none, or a picture still loading. */
function backdropGrid(width: number, height: number, bg: Rgba): Grid | null {
  const id = input.backdrop;
  if (id === 'none') return null;
  // The clouds move. Bound the worst case under every surface without GPU readback.
  if (id === 'nebula') {
    const light = document.documentElement.dataset.theme === 'light';
    return { cols: 1, rows: 1, cell: Math.max(width, height), cells: [light ? [0, 0, 0, 1] : [1, 1, 1, 1]] };
  }
  if (id !== 'custom') return presetGrid(input.backdropCss, width, height, bg);
  const data = BACKDROP_IMAGE.get();
  if (!data) return null;
  const key = pictureKey(data);
  if (picture?.key !== key) {
    if (loading !== key) {
      loading = key;
      const image = new Image();
      image.onload = () => {
        picture = { key, image };
        loading = null;
        refreshGlass();
      };
      image.onerror = () => {
        loading = null;
      };
      image.src = data;
    }
    return null;
  }
  const grid = pictureGrid(picture.image, width, height);
  return grid ? veiled(grid, bg, input.veil) : null;
}

/** What the last refresh decided, for `window.cortexGlass.report()` (only with the perf flag). */
let last: { material: string; intensity: number; levels: object; floors: Floors; worst: Record<string, [number, number]> } | null = null;

/** Works out the levels and floors for the current settings and writes them to the page. */
export function refreshGlass(next?: GlassInput) {
  if (next) input = next;
  const root = document.documentElement;
  const dark = root.dataset.theme !== 'light';
  const glass = input.material === 'glass';
  const material = glassMaterialPref.get();
  const intensity = storedIntensity();
  // Solid has no glass, but the messages' panel over a picture is the same in both.
  const levels = glassLevels(glass ? material : 'regular', glass ? intensity : 50, dark);
  const reduced = transparencyReduced(reduceTransparencyPref.get(), matchMedia(REDUCE_TRANSPARENCY_QUERY).matches);
  const c = colours(root);
  const main = document.querySelector<HTMLElement>('main.main');
  let floors = NO_FLOORS;
  const worst: Record<string, [number, number]> = {};
  if (c) {
    floors = pageFloors(c);
    const box = main?.getBoundingClientRect();
    const grid = box && box.width > 0 ? backdropGrid(box.width, box.height, c.bg) : null;
    if (grid && box) {
      floors = backdropFloors(grid, box.width, box.height, c, levels.panel);
      if (perfOn) {
        const r = regions(box.width, box.height);
        const panelCells = cellsIn(grid, r.panel);
        const page = pageBehind(c.bg, c.bubble, c.text);
        const final = withFloors(levels, floors);
        const under = (pct: number) => cellsIn(grid, r.composer).map((x): Rgba => [c.bg[0] * pct + x[0] * (1 - pct), c.bg[1] * pct + x[1] * (1 - pct), c.bg[2] * pct + x[2] * (1 - pct), 1]);
        worst.panel = [worstContrast(c.muted, c.bg, levels.panel, panelCells), worstContrast(c.muted, c.bg, final.panel, panelCells)];
        worst.composer = [worstContrast(c.muted, c.input, levels.input, [...under(levels.panel / 100), ...page]), worstContrast(c.muted, c.input, final.input, [...under(final.panel / 100), ...page])];
        worst.float = [worstContrast(c.muted, c.elevated, levels.float, [...grid.cells, ...page]), worstContrast(c.muted, c.elevated, final.float, [...grid.cells, ...page])];
      }
    }
  }
  const final = withFloors(levels, floors);
  applyGlassLevels(root, final, material, reduced);
  last = { material, intensity, levels, floors, worst };
}

let installed = false;

/** Re-measures on resize and when the system asks for less transparency; softens the glass while the window is in the background. */
export function installGlass() {
  if (installed) return;
  installed = true;
  const root = document.documentElement;
  let timer = 0;
  window.addEventListener('resize', () => {
    clearTimeout(timer);
    timer = window.setTimeout(() => refreshGlass(), 200);
  });
  matchMedia(REDUCE_TRANSPARENCY_QUERY).addEventListener('change', () => refreshGlass());
  // Inactive: less light and a flatter shadow (tokens.css --glass-focus), as native windows do.
  root.classList.toggle('window-inactive', !document.hasFocus());
  void onWindowFocus((focused) => root.classList.toggle('window-inactive', !focused));
  if (perfOn) (window as { cortexGlass?: object }).cortexGlass = { report: () => last, refresh: () => refreshGlass() };
}
