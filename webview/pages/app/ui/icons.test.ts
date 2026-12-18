/**
 * Every icon name the code asks for is one the set has, so no place falls back to the sparkle;
 * the vendored glyphs are well formed; filled glyphs exist only for known icons.
 */
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { cwd } from 'node:process';
import test from 'node:test';
import { FILL, REGULAR } from './icon-glyphs';
import { isIconName } from './icons';

const PAGES = join(cwd(), 'webview/pages');

function sources(): { file: string; text: string }[] {
  return readdirSync(PAGES, { recursive: true, withFileTypes: true })
    .filter((e) => e.isFile() && e.name.endsWith('.ts') && !e.name.endsWith('.test.ts') && !e.parentPath.includes('generated') && e.name !== 'icon-glyphs.ts')
    .map((e) => ({ file: join(e.parentPath, e.name), text: readFileSync(join(e.parentPath, e.name), 'utf8') }));
}

/** The text of a call's first argument, from just after `(` to the comma or `)` that ends it. */
function firstArgument(text: string, from: number): string {
  let depth = 0;
  for (let i = from; i < text.length; i++) {
    const c = text[i];
    if (c === '(' || c === '[' || c === '{') depth++;
    else if (c === ')' || c === ']' || c === '}') {
      if (depth === 0) return text.slice(from, i);
      depth--;
    } else if (c === ',' && depth === 0) return text.slice(from, i);
  }
  return '';
}

/** The text of a value, from just after `key:` to the comma, `;`, `}` or line end that ends it. */
function value(text: string, from: number): string {
  const end = text.slice(from).search(/[,;}\n]/);
  return text.slice(from, end < 0 ? undefined : from + end);
}

/** The quoted names in an expression, leaving out the ones it compares (`x === 'a' ? 'icon' : …`). */
const literals = (text: string) => [...text.matchAll(/(?<![=!]==\s*)'([a-z][A-Za-z0-9]*)'(?!\s*[=!]==)/g)].map((m) => m[1]!);

/**
 * The icon names the code uses, by the shapes it names them in: `icon(…)`, `icon: …`,
 * `emptyState('…')`, menu and navigation rows whose first argument is the icon, the maps named
 * …ICON(S), and the settings sections' icons in the Rust schema.
 */
function usedNames(): Map<string, string> {
  const used = new Map<string, string>();
  const add = (name: string, file: string) => used.set(name, used.get(name) ?? file.slice(cwd().length + 1));
  for (const { file, text } of sources()) {
    for (const m of text.matchAll(/(?<![\w.])icon\(/g)) for (const n of literals(firstArgument(text, m.index + m[0].length))) add(n, file);
    for (const m of text.matchAll(/\b(?:icon|ic):\s*/g)) for (const n of literals(value(text, m.index + m[0].length))) add(n, file);
    for (const m of text.matchAll(/(?<![\w.])(?:emptyState|navItem|iconEntry|item|row)\(\s*'([a-z][A-Za-z]*)'\s*,\s*'/g)) add(m[1]!, file);
    for (const m of text.matchAll(/\b[A-Z_]*ICONS?\b[^=\n]*=\s*\{([^}]*)\}/g)) for (const v of m[1]!.matchAll(/:\s*'([A-Za-z]+)'/g)) add(v[1]!, file);
  }
  const schema = readFileSync(join(cwd(), 'src-tauri/src/settings/schema.rs'), 'utf8');
  for (const m of schema.matchAll(/\b(?:basic|advanced)\(\w+,\s*"[^"]*",\s*"(\w+)"/g)) add(m[1]!, 'src-tauri/src/settings/schema.rs');
  return used;
}

test('every icon name used in the code is in the set', () => {
  const used = usedNames();
  // The scan must keep finding the code's icons; a pattern that stopped matching would pass empty.
  assert.ok(used.size > 80, `only ${used.size} icon names found; has the scan stopped matching?`);
  const missing = [...used].filter(([name]) => !isIconName(name)).map(([name, file]) => `${name} (${file})`);
  assert.deepEqual(missing, []);
});

test('glyphs are path data on the 256 grid', () => {
  for (const [name, glyph] of [...Object.entries(REGULAR), ...Object.entries(FILL)]) {
    for (const d of typeof glyph === 'string' ? [glyph] : glyph!) assert.match(d, /^[Mm][-\d.,\sA-Za-z]+$/, name);
  }
});

test('a filled glyph belongs to a known icon', () => {
  for (const name of Object.keys(FILL)) assert.ok(isIconName(name), name);
});
