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
