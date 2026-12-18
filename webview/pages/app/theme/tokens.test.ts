/**
 * Every text colour token on every surface token reaches WCAG AA (4.5:1), in both themes and in
 * every palette and accent the Appearance settings offer; text on solid fills too; the accent,
 * which draws the focus ring and selected controls, reaches 3:1. Read from tokens.css itself, so
 * a token changed there is measured as shipped.
 */
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { cwd } from 'node:process';
import test from 'node:test';
import { ACCENTS, BACKGROUNDS } from './appearance';
import { AA_TEXT, AA_UI, contrast, over, parseColor, type Rgba, readableOn } from './contrast';

const CSS = readFileSync(join(cwd(), 'webview', 'static', 'styles', 'tokens.css'), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');

/** The declarations of the first block whose selector is exactly `selector`. */
function block(selector: string): Map<string, string> {
  const at = CSS.indexOf(`${selector} {`);
  assert.ok(at >= 0, `tokens.css has no block ${selector}`);
  const body = CSS.slice(CSS.indexOf('{', at) + 1, CSS.indexOf('}', at));
  const out = new Map<string, string>();
  for (const decl of body.split(';')) {
    const m = decl.match(/^\s*(--[\w-]+)\s*:\s*([\s\S]+?)\s*$/);
    if (m) out.set(m[1]!, m[2]!);
  }
  return out;
}

const THEMES = {
  dark: block(':root,\n:root[data-theme="dark"]'),
  light: block(':root[data-theme="light"]'),
};

/** Text tokens, and the surfaces text sits on. */
const TEXT = ['--text', '--text-secondary', '--text-muted', '--accent', '--accent-strong', '--danger', '--success', '--success-text', '--warning'];
const SURFACES = ['--bg', '--bg-sidebar', '--bg-elevated', '--bg-input', '--bg-bubble', '--bg-code'];
/** Text that sits on a hovered or selected row: menu entries (with their hints) and sidebar rows. */
const ROW_TEXT = ['--text', '--text-secondary', '--text-muted', '--accent-strong', '--danger'];
/** Solid fills and the token for text on them. */
const FILLS: [string, string][] = [
  ['--accent', '--accent-contrast'],
  ['--danger', '--danger-contrast'],
  ['--success', '--success-contrast'],
];
/** Artifact types' colours: an icon on its type's tinted tile (gallery-previews D6), a part one must see. */
const KINDS = ['--kind-document', '--kind-slides', '--kind-sheet', '--kind-app', '--kind-image', '--kind-diagram', '--kind-code'];
/** What a theme block defines that is not a text or surface colour measured here, and why. */
const NOT_MEASURED = new Set([
  '--bg-hover', // measured laid over the menus and the sidebar
  '--bg-active', // the same
  '--accent-soft', // measured under --accent-strong (tags)
  '--border', // a hairline between areas that are told apart by their content
  '--border-strong',
  '--primary-btn', // the accent
  '--primary-btn-text', // the accent's contrast
  '--shadow',
  '--shadow-composer',
  '--overlay', // dims the page behind a dialog
  '--scrollbar',
  '--scrollbar-hover',
  '--control-highlight',
  '--bg-track',
  '--bg-input-sunken',
]);

function color(tokens: Map<string, string>, name: string): Rgba {
  const value = tokens.get(name);
  assert.ok(value, `token ${name} is missing`);
  const resolved = value.startsWith('var(') ? tokens.get(value.slice(4, -1)) : value;
  const c = resolved && parseColor(resolved);
  assert.ok(c, `token ${name} is not a colour: ${value}`);
  return c;
}

/** Each failing pair as "fg on bg = ratio", so one run shows them all. */
function failures(pairs: [string, Rgba, Rgba][], min: number): string[] {
  return pairs
    .map(([label, fg, bg]) => [label, contrast(fg, bg)] as const)
    .filter(([, r]) => r < min)
    .map(([label, r]) => `${label} = ${r.toFixed(2)}`);
}

for (const [theme, tokens] of Object.entries(THEMES)) {
  test(`${theme}: every token in the theme block is measured or set aside with a reason`, () => {
    const known = new Set([...TEXT, ...SURFACES, ...FILLS.flat(), ...KINDS, ...NOT_MEASURED]);
    assert.deepEqual(
      [...tokens.keys()].filter((k) => !known.has(k)),
      []
    );
  });

  test(`${theme}: each artifact type's icon reaches 3:1 on its tile`, () => {
    const elevated = over(color(tokens, '--bg-elevated'), parseColor('#808080')!);
    const pairs: [string, Rgba, Rgba][] = KINDS.map((k) => {
      const [r, g, b] = color(tokens, k);
      // The tile: the colour mixed 28% (hovered, the strongest) into --bg-elevated.
      return [`${k} on its tile`, color(tokens, k), over([r, g, b, 0.28], elevated)];
    });
    assert.deepEqual(failures(pairs, AA_UI), []);
  });

  test(`${theme}: text reaches 4.5:1 on every surface, hovered and selected rows included`, () => {
    const pairs: [string, Rgba, Rgba][] = [];
    const opaque = (name: string) => over(color(tokens, name), parseColor('#808080')!);
    for (const fg of TEXT) for (const bg of SURFACES) pairs.push([`${fg} on ${bg}`, color(tokens, fg), opaque(bg)]);
    for (const fg of ROW_TEXT)
      for (const tint of ['--bg-hover', '--bg-active']) for (const under of ['--bg-elevated', '--bg-sidebar']) pairs.push([`${fg} on ${tint} over ${under}`, color(tokens, fg), over(color(tokens, tint), opaque(under))]);
    pairs.push(['--accent-strong on --accent-soft over --bg', color(tokens, '--accent-strong'), over(color(tokens, '--accent-soft'), opaque('--bg'))]);
    // Status badges: the text on its own colour at 14% (settings.css .status-badge), UX audit U3-18.
    for (const [ink, tone] of [
      ['--success-text', '--success'],
      ['--warning', '--warning'],
    ] as const)
      for (const under of ['--bg', '--bg-elevated']) {
        const [r, g, b] = color(tokens, tone);
        pairs.push([`${ink} on ${tone} 14% over ${under}`, color(tokens, ink), over([r, g, b, 0.14], opaque(under))]);
      }
    assert.deepEqual(failures(pairs, AA_TEXT), []);
  });

  test(`${theme}: text on solid fills reaches 4.5:1`, () => {
    assert.deepEqual(
      failures(
        FILLS.map(([fill, ink]) => [`${ink} on ${fill}`, color(tokens, ink), color(tokens, fill)]),
        AA_TEXT
      ),
      []
    );
  });

  test(`${theme}: the accent (focus ring, selected controls) reaches 3:1 on page, menu and input`, () => {
    assert.deepEqual(
      failures(
        ['--bg', '--bg-elevated', '--bg-input'].map((bg) => [`--accent on ${bg}`, color(tokens, '--accent'), color(tokens, bg)]),
        AA_UI
      ),
      []
    );
  });
}

test('every palette: text on its surfaces, its accent as text, and text on its accent', () => {
  const bad: string[] = [];
  for (const palette of BACKGROUNDS) {
    for (const theme of ['dark', 'light'] as const) {
      const tokens = THEMES[theme];
      const s = palette[theme];
      const surfaces: [string, string][] = [
        ['bg', s.bg],
        ['sidebar', s.sidebar],
        ['elevated', s.elevated],
        ['input', s.input],
        ['bubble', s.bubble],
        ['code', s.code],
      ];
      const pairs: [string, Rgba, Rgba][] = [];
      for (const fg of ['--text', '--text-secondary', '--text-muted', '--danger', '--success', '--warning']) for (const [name, bg] of surfaces) pairs.push([`${palette.id} ${theme}: ${fg} on ${name}`, color(tokens, fg), parseColor(bg)!]);
      const accent = palette.accent[theme];
      for (const [name, bg] of surfaces.slice(0, 3)) pairs.push([`${palette.id} ${theme}: accent on ${name}`, parseColor(accent)!, parseColor(bg)!]);
      pairs.push([`${palette.id} ${theme}: text on accent`, parseColor(readableOn(accent))!, parseColor(accent)!]);
      bad.push(...failures(pairs, AA_TEXT));
    }
  }
  assert.deepEqual(bad, []);
});

test('every accent preset: as text on the default surfaces, and text on it', () => {
  const graphite = BACKGROUNDS[0]!;
  const bad: string[] = [];
  for (const preset of ACCENTS) {
    for (const theme of ['dark', 'light'] as const) {
      const accent = parseColor(preset[theme])!;
      const pairs: [string, Rgba, Rgba][] = [
        [`${preset.id} ${theme} on bg`, accent, parseColor(graphite[theme].bg)!],
        [`${preset.id} ${theme} on elevated`, accent, parseColor(graphite[theme].elevated)!],
        [`text on ${preset.id} ${theme}`, parseColor(readableOn(preset[theme]))!, accent],
      ];
      bad.push(...failures(pairs, AA_TEXT));
    }
  }
  assert.deepEqual(bad, []);
});

test('the default palette is the tokens.css theme', () => {
  const graphite = BACKGROUNDS[0]!;
  for (const theme of ['dark', 'light'] as const) {
    assert.equal(THEMES[theme].get('--bg'), graphite[theme].bg);
    assert.equal(THEMES[theme].get('--bg-bubble'), graphite[theme].bubble);
    assert.equal(THEMES[theme].get('--accent'), graphite.accent[theme]);
  }
});
