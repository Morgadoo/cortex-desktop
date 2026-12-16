#!/usr/bin/env node
//
// Fails when a stylesheet uses a literal where a design token belongs, so type and colour stay
// on the scales in webview/static/styles/tokens.css (the only file allowed literals):
//
//   1. a font size that is not a token, `inherit`, or relative to the parent (`em`, `%`), and a
//      `font:` shorthand with a literal size;
//   2. a font weight that is not a token;
//   3. a unitless line height that is not a token (a pixel height tied to a box is allowed);
//   4. a colour literal (hex, rgb(), hsl(), oklch(), a named colour), except a colour computed
//      from a hue the interface sets (`hsl(var(--agent-hue) …)`);
//   5. `var(--name)` with no fallback where nothing defines `--name` (a stylesheet, or the
//      interface's code through setProperty or a style key);
//   6. a `:focus` rule that removes the outline and draws no other indicator.
//
// The rules check themselves first on samples (one failing and one passing each), so a broken
// rule fails the run instead of passing everything.
//
//   node scripts/check-tokens.mjs

import { readdirSync, readFileSync } from 'node:fs';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const webview = join(root, 'webview');
const TOKENS = 'static/styles/tokens.css';
const CHECKED = ['styles/app/', 'static/styles/'];

/**
 * `:focus` rules allowed to remove the outline alone, with the reason. Selectors as written,
 * whitespace collapsed.
 */
const FOCUS_RESETS = new Map([[':where(button, a, summary, [role="tab"], [tabindex]):focus', 'the reset; its :focus-visible partner below draws --focus-ring']]);

const NAMED = /\b(white|black|red|green|blue|gray|grey|silver|orange|yellow|purple|pink|navy|teal|maroon|olive|lime|aqua|fuchsia|brown|gold|indigo|violet|crimson|tomato|coral|salmon)\b/i;
const COLOUR_PROPS =
  /^(color|background|background-color|border|border-(top|right|bottom|left)(-color)?|border-color|outline|outline-color|fill|stroke|box-shadow|text-shadow|caret-color|accent-color|text-decoration|text-decoration-color|column-rule)$/;

/** Removes `var(...)` calls (nested ones too), so what is left are the literals. */
function withoutVars(value) {
  let out = value;
  for (let prev = ''; prev !== out; ) {
    prev = out;
    out = out.replace(/var\([^()]*\)/g, 'VAR');
  }
  return out;
}

/** Comments become spaces, newlines kept, so line numbers still match the file. */
function stripComments(css) {
  return css.replace(/\/\*[\s\S]*?\*\//g, (c) => c.replace(/[^\n]/g, ' '));
}

/** Each innermost rule: its selector, its declarations as [prop, value, line]. */
function rules(css) {
  const text = stripComments(css);
  const out = [];
  for (const m of text.matchAll(/([^{}]*)\{([^{}]*)\}/g)) {
    const selector = m[1].trim().replace(/\s+/g, ' ');
    let line = text.slice(0, m.index + m[1].length).split('\n').length;
    const decls = [];
    for (const part of m[2].split(';')) {
      const d = part.match(/^\s*([\w-]+)\s*:\s*([\s\S]*?)\s*$/);
      if (d) decls.push([d[1].toLowerCase(), d[2].replace(/\s*!important$/, ''), line + (part.match(/^\s*/)[0].split('\n').length - 1)]);
      line += part.split('\n').length - 1;
    }
    out.push({ selector, decls });
  }
  return out;
}

/** Every custom property a stylesheet defines. */
function definedIn(css) {
  return [...stripComments(css).matchAll(/(?:^|[;{\s])(--[\w-]+)\s*:/g)].map((m) => m[1]);
}

/** The problems in one stylesheet's text; `defined` is every custom property known. */
export function problems(css, defined) {
  const found = [];
  for (const { selector, decls } of rules(css)) {
    const props = new Map(decls.map(([p, v]) => [p, v]));
    for (const [prop, value, line] of decls) {
      const bare = withoutVars(value);
      const say = (why) => found.push({ line, rule: `${selector} { ${prop}: ${value} }`, why });
      if (prop.startsWith('--')) continue;
      if (prop === 'font-size' && !/^(VAR|inherit|initial|unset|[\d.]+(em|%))$/.test(bare) && !(/^(calc|max|min|clamp)\(/.test(bare) && !/\d(px|rem|pt)\b/.test(bare))) say('font size: use a --fs-* token (or em/% of the parent)');
      if (prop === 'font' && /\d(px|rem|pt)\b/.test(bare)) say('font shorthand with a literal size: use font-size: var(--fs-*) and the other longhands');
      if (prop === 'font-weight' && !/^(VAR|inherit|initial|unset)$/.test(bare)) say('font weight: use a --fw-* token');
      if (prop === 'line-height' && /^[\d.]+$/.test(bare)) say('unitless line height: use a --lh-* token');
      const literal = bare.replace(/hsla?\(VAR[^)]*\)/g, '');
      if (/#[0-9a-f]{3,8}\b/i.test(literal) || /\b(rgba?|hsla?|oklch|oklab|lab|lch|hwb|color)\(/i.test(literal) || (COLOUR_PROPS.test(prop) && NAMED.test(literal))) say('colour literal: name it in tokens.css and use var(--name)');
      for (const v of value.matchAll(/var\(\s*(--[\w-]+)\s*\)/g)) if (!defined.has(v[1])) say(`${v[1]} is defined nowhere`);
    }
    const outline = props.get('outline');
    if (/:focus/.test(selector) && outline && /^(none|0)$/.test(outline.trim()) && !FOCUS_RESETS.has(selector)) {
      const shows = ['box-shadow', 'border-color', 'border', 'outline-color', 'text-decoration'].some((p) => props.has(p) && !/^(none|0)$/.test(props.get(p)));
      if (!shows) found.push({ line: decls[0][2], rule: selector, why: 'focus rule removes the outline and draws no other indicator (box-shadow, border-color)' });
    }
  }
  return found;
}

/** Each rule on a sample it must reject and one it must accept. */
function selfTest() {
  const defined = new Set(['--fs-sm', '--fw-bold', '--lh-normal', '--text', '--agent-hue', '--focus-ring']);
  const cases = [
    ['.a { font-size: 12px }', 1],
    ['.a { font-size: 0.8rem }', 1],
    ['.a { font-size: var(--fs-sm) }', 0],
    ['.a { font-size: 0.86em }', 0],
    ['.a { font: 600 12px/1.5 monospace }', 1],
    ['.a { font: inherit }', 0],
    ['.a { font-weight: 600 }', 1],
    ['.a { font-weight: var(--fw-bold) }', 0],
    ['.a { line-height: 1.5 }', 1],
    ['.a { line-height: 17px }', 0],
    ['.a { line-height: var(--lh-normal) }', 0],
    ['.a { color: #333 }', 1],
    ['.a { background: rgb(0 0 0 / 0.4) }', 1],
    ['.a { color: white }', 1],
    ['.a { white-space: nowrap; color: var(--text) }', 0],
    ['.a { background: hsl(var(--agent-hue) 60% 50%) }', 0],
    ['.a { background: color-mix(in srgb, var(--text) 20%, transparent) }', 0],
    ['.a { color: var(--card) }', 1],
    ['.a { color: var(--card, var(--text)) }', 0],
    ['.a:focus-visible { outline: none }', 1],
    ['.a:focus-visible { outline: none; box-shadow: var(--focus-ring) }', 0],
    ['@media (x) { .a { font-size: 9px } }', 1],
  ];
  const wrong = cases.filter(([css, n]) => problems(css, defined).length !== n);
  if (wrong.length) {
    console.error('check-tokens: the rules are broken; these samples gave the wrong answer:');
    for (const [css, n] of wrong) console.error(`  ${css}  (expected ${n} problem${n === 1 ? '' : 's'})`);
    process.exit(1);
  }
}

selfTest();

const all = readdirSync(webview, { recursive: true, withFileTypes: true })
  .filter((e) => e.isFile())
  .map((e) => relative(webview, join(e.parentPath, e.name)).split('\\').join('/'));
const sheets = all.filter((f) => f.endsWith('.css') && CHECKED.some((dir) => f.startsWith(dir))).sort();

const defined = new Set();
for (const f of sheets) for (const name of definedIn(readFileSync(join(webview, f), 'utf8'))) defined.add(name);
// Set by the interface's code: style.setProperty('--x', …) or a `'--x':` style key.
for (const f of all.filter((f) => f.endsWith('.ts'))) {
  const ts = readFileSync(join(webview, f), 'utf8');
  for (const m of ts.matchAll(/setProperty\(\s*['"`](--[\w-]+)|['"](--[\w-]+)['"]\s*:/g)) defined.add(m[1] ?? m[2]);
}

const found = [];
for (const f of sheets.filter((f) => f !== TOKENS)) {
  for (const p of problems(readFileSync(join(webview, f), 'utf8'), defined)) found.push(`webview/${f}:${p.line}: ${p.why}\n    ${p.rule}`);
}

if (found.length) {
  console.error(`check-tokens: ${found.length} literal${found.length === 1 ? '' : 's'} where a token belongs (tokens live in webview/${TOKENS}):\n`);
  for (const line of found) console.error(line);
  process.exit(1);
}
console.log(`check-tokens: ${sheets.length} stylesheets use tokens only`);
