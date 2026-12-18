/**
 * The glass material (static/styles/glass.css) puts a pale or dark tint behind the floating
 * surfaces it lists. A surface whose text colour is meant for a solid fill (the page's background
 * colour, or a `--*-contrast` token) would then be pale on pale, as the toasts were: glass.css must
 * give each such surface a text colour of its own. Read from the stylesheets as shipped.
 */
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { cwd } from 'node:process';
import test from 'node:test';
import { blurDrawn, storedMaterial } from './appearance';

const strip = (css: string) => css.replace(/\/\*[\s\S]*?\*\//g, '');
const GLASS = strip(readFileSync(join(cwd(), 'webview', 'static', 'styles', 'glass.css'), 'utf8'));

/** Every stylesheet of the app window under `dir`, but glass.css itself. */
function sheets(dir: string): string[] {
  return readdirSync(dir, { recursive: true, withFileTypes: true })
    .filter((e) => e.isFile() && e.name.endsWith('.css') && e.name !== 'glass.css')
    .map((e) => strip(readFileSync(join(e.parentPath, e.name), 'utf8')));
}
const APP = [...sheets(join(cwd(), 'webview', 'styles')), ...sheets(join(cwd(), 'webview', 'static', 'styles'))].join('\n');

/** The rules of a stylesheet as [selector, body] pairs; nested at-rules are read as plain rules. */
function rules(css: string): [string, string][] {
  return [...css.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map((m) => [m[1]!.trim(), m[2]!]);
}

/** The classes glass.css tints: the list in its first rule that sets `--glass-tint` as background. */
function tinted(): string[] {
  const rule = rules(GLASS).find(([, body]) => /background:\s*var\(--glass-tint\)/.test(body));
  assert.ok(rule, 'glass.css tints no surface');
  return [...rule[0].matchAll(/\.([\w-]+)/g)].map((m) => m[1]!);
}

/** Text colours meant for a solid fill, unreadable on a tint of the page's own colour. */
const FILL_TEXT = /(^|;)\s*color:\s*var\(--(bg|[\w-]+-contrast)\)/;

test('every glass surface whose text is meant for a solid fill gets a text colour in glass.css', () => {
  const surfaces = tinted();
  assert.ok(surfaces.includes('toast'), 'the toast is no longer tinted: update this test');
  const glassColoured = rules(GLASS)
    .filter(([, body]) => /(^|;)\s*color:/.test(body))
    .map(([selector]) => selector);
  for (const [selector, body] of rules(APP)) {
    if (!FILL_TEXT.test(body)) continue;
    for (const part of selector.split(',').map((s) => s.trim())) {
      const own = part.match(/^\.([\w-]+)$/);
      // Only a surface glass.css tints, or one of its variants (.toast-error is a .toast).
      const surface = own && surfaces.find((s) => own[1] === s || own[1]!.startsWith(`${s}-`));
      if (!surface) continue;
      assert.ok(
        glassColoured.some((g) => g.split(',').some((s) => s.trim().endsWith(`.${own[1]}`))),
        `.${own[1]} sets a text colour for a solid fill, and glass.css gives it none of its own`
      );
    }
  }
});

test('where no blur is drawn, every surface glass tints is opaque and unblurred', () => {
  const off = rules(GLASS).filter(([selector]) => selector.includes('html[data-blur="off"]'));
  const unblurred = off.find(([, body]) => /backdrop-filter:\s*none/.test(body));
  assert.ok(unblurred, 'glass.css turns no blur off');
  for (const surface of tinted()) assert.ok(unblurred[0].includes(`.${surface}`), `.${surface} keeps a blur that is not drawn`);
  // The tint itself becomes the solid surface (tokens.css).
  const tokens = strip(readFileSync(join(cwd(), 'webview', 'static', 'styles', 'tokens.css'), 'utf8'));
  // As specific as the light theme's glass block (and after it), or the light theme stays translucent.
  assert.match(tokens, /html\[data-blur="off"\]\[data-material\]\s*\{[^}]*--glass-tint:\s*var\(--bg-elevated\)[^}]*--glass-tint-input:\s*var\(--bg-input\)/);
  assert.ok(tokens.indexOf('html[data-blur="off"][data-material]') > tokens.indexOf('html[data-material="glass"][data-theme="light"]'));
  // Menus, dialogs and the palette (a .modal) take the opaque surface in either material.
  const opaque = off.find(([, body]) => /background:\s*var\(--bg-elevated\)/.test(body));
  for (const surface of ['menu', 'flyout', 'modal']) assert.ok(opaque?.[0].includes(`.${surface}`), `.${surface} is not opaque without blur`);
});

test('the material per engine: glass stays the default, and blurs only where the engine draws it', () => {
  const all = () => true;
  const none = () => false;
  const prefixedOnly = (property: string) => property.startsWith('-webkit-');
  // WebKitGTK without compositing: the backend says no, whatever CSS.supports claims.
  assert.equal(blurDrawn(false, all), false);
  // Composited WebKitGTK, WebKit on macOS (prefixed), WebView2.
  assert.equal(blurDrawn(true, all), true);
  assert.equal(blurDrawn(undefined, prefixedOnly), true);
  // An engine with no backdrop-filter at all.
  assert.equal(blurDrawn(undefined, none), false);
  assert.equal(blurDrawn(true, none), false);
  // The stored choice is untouched: glass unless the person chose solid.
  assert.equal(storedMaterial(), 'glass');
});
