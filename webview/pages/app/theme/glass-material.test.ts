/**
 * The glass materials and their contrast floors (openspec glass-materials): Normal is the look
 * before; the materials and the intensity order as their names say; and muted text on every glass
 * surface keeps 4.5:1 in every material, intensity, palette and theme, over the page and over
 * every preset backdrop and three hard pictures (bright, busy, dark), once the floors are applied.
 */
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { cwd } from 'node:process';
import test from 'node:test';
import { BACKDROPS, BACKGROUNDS } from './appearance';
import { AA_TEXT, over, parseColor, type Rgba } from './contrast';
import { backdropFloors, cellsIn, coverCrop, type GlassColours, type Grid, pageFloors, presetGrid, regions, veiled, worstContrast } from './glass-backdrop';
import { GLASS_MATERIALS, type GlassMaterial, glassLevels, pageBehind, tintFloor, transparencyReduced, withFloors } from './glass-material';

const CSS = readFileSync(join(cwd(), 'webview', 'static', 'styles', 'tokens.css'), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');

function token(selector: string, name: string): Rgba {
  const at = CSS.indexOf(`${selector} {`);
  const body = CSS.slice(CSS.indexOf('{', at) + 1, CSS.indexOf('}', at));
  const m = body.match(new RegExp(`${name}:\\s*([^;]+);`));
  const c = m ? parseColor(m[1]!) : null;
  assert.ok(c, `${name} in ${selector}`);
  return c;
}

const TEXT = {
  dark: { text: token(':root,\n:root[data-theme="dark"]', '--text'), muted: token(':root,\n:root[data-theme="dark"]', '--text-muted') },
  light: { text: token(':root[data-theme="light"]', '--text'), muted: token(':root[data-theme="light"]', '--text-muted') },
};

function colours(palette: (typeof BACKGROUNDS)[number], theme: 'dark' | 'light'): GlassColours {
  const s = palette[theme];
  const bg = parseColor(s.bg)!;
  const solid = (v: string) => over(parseColor(v)!, bg);
  return { bg, elevated: solid(s.elevated), input: solid(s.input), bubble: solid(s.bubble), ...TEXT[theme] };
}

const MATERIALS = GLASS_MATERIALS.map((m) => m.id);
const INTENSITIES = [0, 25, 50, 75, 100];
const W = 1100;
const H = 860;

/** A picture as a grid: `paint(x, y)` at each cell's centre. */
function picture(paint: (x: number, y: number) => Rgba, cell = 24): Grid {
  const cols = Math.ceil(W / cell);
  const rows = Math.ceil(H / cell);
  const cells: Rgba[] = [];
  for (let r = 0; r < rows; r++) for (let c = 0; c < cols; c++) cells.push(paint((c + 0.5) * cell, (r + 0.5) * cell));
  return { cols, rows, cell, cells };
}

/** The three hard backgrounds of the report: nearly white, a busy pattern from black to white, nearly black. */
const HARD: Record<string, Grid> = {
  bright: picture(() => [1, 0.97, 0.88, 1]),
  busy: picture((x, y) => {
    const v = (Math.sin(x / 37) * Math.cos(y / 23) + 1) / 2;
    return (Math.floor(x / 48) + Math.floor(y / 48)) % 2 ? [v, 1 - v, 0.5, 1] : [1 - v, 0.2, v, 1];
  }),
  dark: picture(() => [0.03, 0.03, 0.06, 1]),
};

test('Normal at intensity 50 is the glass as it was', () => {
  assert.deepEqual(glassLevels('regular', 50, true), { float: 96, input: 70, panel: 58, blur: 22, sat: 1.7, light: 1 });
  assert.deepEqual(glassLevels('regular', 50, false), { float: 96, input: 66, panel: 58, blur: 22, sat: 1.6, light: 1 });
});

test('Transparente is clearer than Normal, Fosco more opaque and more blurred; intensity clears and lights the glass', () => {
  for (const dark of [true, false]) {
    const [clear, regular, frosted] = (['clear', 'regular', 'frosted'] as GlassMaterial[]).map((m) => glassLevels(m, 50, dark));
    for (const k of ['float', 'input', 'panel'] as const) assert.ok(clear![k] < regular![k] && regular![k] < frosted![k], k);
    assert.ok(clear!.blur < regular!.blur && regular!.blur < frosted!.blur);
    for (const m of MATERIALS) {
      const low = glassLevels(m, 0, dark);
      const high = glassLevels(m, 100, dark);
      assert.ok(high.input < low.input && high.blur > low.blur && high.light > low.light, m);
    }
  }
});

test('the floor is the least opacity that keeps AA', () => {
  const white: Rgba = [1, 1, 1, 1];
  const black: Rgba = [0, 0, 0, 1];
  const grey: Rgba = [0.55, 0.55, 0.55, 1];
  assert.equal(tintFloor(white, black, [black]), 0);
  assert.equal(tintFloor(grey, [0.5, 0.5, 0.5, 1], [grey]), 100);
  const f = tintFloor(white, black, [white]);
  assert.ok(f > 0 && f < 100);
  assert.ok(worstContrast(white, black, f, [white]) >= AA_TEXT);
  assert.ok(worstContrast(white, black, f - 1, [white]) < AA_TEXT);
});

test('muted text on glass keeps AA over the page in every material, intensity and palette', () => {
  const bad: string[] = [];
  for (const palette of BACKGROUNDS) {
    for (const theme of ['dark', 'light'] as const) {
      const c = colours(palette, theme);
      const page = pageBehind(c.bg, c.bubble, c.text);
      const floors = pageFloors(c);
      for (const m of MATERIALS) {
        for (const i of INTENSITIES) {
          const l = withFloors(glassLevels(m, i, theme === 'dark'), floors);
          const where = `${palette.id} ${theme} ${m} ${i}`;
          if (worstContrast(c.muted, c.elevated, l.float, page) < AA_TEXT) bad.push(`${where}: menu`);
          if (worstContrast(c.muted, c.input, l.input, page) < AA_TEXT) bad.push(`${where}: composer`);
        }
      }
    }
  }
  assert.deepEqual(bad, []);
});

/** The worst contrast of muted text on the panel, the composer and a menu over `grid`, with floors or without. */
function worst(grid: Grid, c: GlassColours, m: GlassMaterial, i: number, dark: boolean, floored: boolean) {
  const levels = glassLevels(m, i, dark);
  const l = floored ? withFloors(levels, backdropFloors(grid, W, H, c, levels.panel)) : levels;
  const r = regions(W, H);
  const page = pageBehind(c.bg, c.bubble, c.text);
  const underComposer = cellsIn(grid, r.composer).map((x) => over([c.bg[0], c.bg[1], c.bg[2], l.panel / 100], x));
  return Math.min(worstContrast(c.muted, c.bg, l.panel, cellsIn(grid, r.panel)), worstContrast(c.muted, c.input, l.input, [...underComposer, ...page]), worstContrast(c.muted, c.elevated, l.float, [...grid.cells, ...page]));
}

test('over every preset backdrop and three hard pictures, the floors keep muted text AA', () => {
  const bad: string[] = [];
  for (const theme of ['dark', 'light'] as const) {
    const c = colours(BACKGROUNDS[0]!, theme);
    const grids: [string, Grid][] = [
      ...BACKDROPS.filter((b) => b.css).map((b): [string, Grid] => [b.id, presetGrid(b.css, W, H, c.bg)]),
      ...Object.entries(HARD).flatMap(([id, g]): [string, Grid][] => [
        [`${id} veil 0`, g],
        [`${id} veil 0.3`, veiled(g, c.bg, 0.3)],
      ]),
    ];
    for (const [id, grid] of grids) for (const m of MATERIALS) for (const i of [0, 50, 100]) if (worst(grid, c, m, i, theme === 'dark', true) < AA_TEXT) bad.push(`${theme} ${id} ${m} ${i}`);
  }
  assert.deepEqual(bad, []);
});

test('without the floors the hard pictures fail: the floors are what keeps them readable', () => {
  const dark = colours(BACKGROUNDS[0]!, 'dark');
  const light = colours(BACKGROUNDS[0]!, 'light');
  assert.ok(worst(HARD.bright!, dark, 'regular', 50, true, false) < AA_TEXT);
  assert.ok(worst(HARD.dark!, light, 'regular', 50, false, false) < AA_TEXT);
  assert.ok(worst(HARD.busy!, dark, 'clear', 50, true, false) < AA_TEXT);
});

test('a preset is its gradients over the page colour', () => {
  const bg: Rgba = [0, 0, 0, 1];
  const g = presetGrid('radial-gradient(400px 400px at 50% 50%, rgba(255,0,0,.5), transparent 50%)', 960, 960, bg, 24);
  const centre = g.cells[20 * g.cols + 20]!;
  assert.ok(centre[0] > 0.45 && centre[1] === 0);
  assert.deepEqual(g.cells[0], bg);
});

test('a picture is cropped as cover shows it', () => {
  assert.deepEqual(coverCrop(2000, 1000, 1000, 1000), { x: 500, y: 0, w: 1000, h: 1000 });
  assert.deepEqual(coverCrop(1000, 2000, 1000, 500), { x: 0, y: 750, w: 1000, h: 500 });
});

test('less transparency: the setting or the system', () => {
  assert.equal(transparencyReduced(false, false), false);
  assert.equal(transparencyReduced(true, false), true);
  assert.equal(transparencyReduced(false, true), true);
});
