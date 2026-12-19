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

test('where no blur is drawn, or less transparency is asked for, every surface glass tints is opaque and unblurred', () => {
  const off = rules(GLASS).filter(([selector]) => selector.includes('html:is([data-blur="off"], [data-transparency="reduced"])'));
  const unblurred = off.find(([, body]) => /backdrop-filter:\s*none/.test(body));
  assert.ok(unblurred, 'glass.css turns no blur off');
  for (const surface of tinted()) assert.ok(unblurred[0].includes(`.${surface}`), `.${surface} keeps a blur that is not drawn`);
  // The tint itself becomes the solid surface (tokens.css).
  const tokens = strip(readFileSync(join(cwd(), 'webview', 'static', 'styles', 'tokens.css'), 'utf8'));
  // As specific as the light theme's glass block (and after it), or the light theme stays translucent.
  const opaqueTokens = 'html:is([data-blur="off"], [data-transparency="reduced"])[data-material]';
  assert.match(tokens, /html:is\(\[data-blur="off"\], \[data-transparency="reduced"\]\)\[data-material\]\s*\{[^}]*--glass-tint:\s*var\(--bg-elevated\)[^}]*--glass-tint-input:\s*var\(--bg-input\)/);
  assert.ok(tokens.indexOf(opaqueTokens) > tokens.lastIndexOf('html[data-material="glass"][data-theme="light"]'));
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

// ------------------------------------------------------------------ light (openspec glass-light)

/** glass.css's light section: everything after its heading. */
const LIGHT = GLASS.slice(GLASS.indexOf('@property --hx'));

test('the light animates only opacity and transform, and nothing that repaints each frame', () => {
  const frames = [...LIGHT.matchAll(/@keyframes\s+([\w-]+)\s*\{((?:[^{}]*\{[^{}]*\})*)[^{}]*\}/g)];
  assert.ok(frames.length >= 2, 'no keyframes found in the light section');
  for (const [, name, body] of frames) {
    for (const [, decls] of body!.matchAll(/\{([^{}]*)\}/g)) {
      for (const prop of [...decls!.matchAll(/([\w-]+)\s*:/g)].map((m) => m[1])) assert.ok(prop === 'opacity' || prop === 'transform', `@keyframes ${name} animates ${prop}`);
    }
  }
  // No transition or animation of a filter, a background position or a mask.
  for (const [selector, body] of rules(LIGHT)) {
    for (const m of body.matchAll(/(?:transition|animation)[\w-]*\s*:\s*([^;]+)/g)) assert.ok(!/filter|background|mask/.test(m[1]!), `${selector} animates ${m[1]}`);
  }
});

test('a loop runs only while the AI works, and stops while the window is in the background', () => {
  for (const [selector, body] of rules(LIGHT)) {
    if (/animation-play-state:\s*running/.test(body) || /animation:[^;]*infinite(?![^;]*paused)/.test(body)) assert.ok(selector.includes('html.ai-working'), `${selector} loops outside html.ai-working`);
  }
  const pause = rules(LIGHT).find(([selector]) => selector.includes('html.ai-paused'));
  assert.ok(pause && /animation-play-state:\s*paused/.test(pause[1]), 'nothing pauses the glow in the background');
});

test('the light is the glass material’s only, and moves nothing without full motion', () => {
  for (const [selector, body] of rules(LIGHT)) {
    if (/^@property|^from|^to|^\d+%|^@keyframes/.test(selector)) continue;
    for (const part of selector.split(/,(?![^()]*\))/).map((s) => s.trim())) {
      // The glow's own parts are drawn only inside .composer-glow, which only glass shows.
      if (part === '.composer-glow' && /display:\s*none/.test(body)) continue;
      if (/\.composer-glow(-[\w-]+)?( :is\([^)]*\))?$/.test(part) && part !== '.composer-glow') continue;
      assert.ok(part.includes('html[data-material="glass"]'), `${part} applies outside the glass material`);
    }
    // The pointer's light (the rim, the hover light) needs full motion and a drawn blur.
    if (/::before|\.hover-lit/.test(selector) && !/content:\s*none/.test(body) && !/^html\[data-material="glass"\] :is\(/.test(selector))
      assert.ok(selector.includes('[data-motion="full"]') && selector.includes('[data-blur="off"]'), selector);
  }
  // With animations off, the glow is not drawn at all; high contrast lights nothing.
  const shown = rules(LIGHT).find(([selector, body]) => selector.endsWith('.composer-glow') && /display:\s*block/.test(body));
  assert.ok(shown?.[0].includes('[data-motion="off"]') && shown[0].includes('[data-contrast="high"]'), 'the glow shows with animations off or high contrast');
  // Reduced motion, or no compositing: the ring stands still.
  assert.ok(rules(LIGHT).some(([selector, body]) => selector.includes('[data-motion="reduced"]') && selector.includes('[data-blur="off"]') && selector.endsWith('.composer-glow-spin') && /animation:\s*none/.test(body)));
});

test('glass.css bends nothing with an SVG filter: WebKitGTK drops the whole backdrop-filter, blur and all', () => {
  const all = `${GLASS}\n${APP}`;
  assert.ok(!/backdrop-filter:[^;]*url\(/.test(all), 'a backdrop-filter uses an SVG filter');
});

test('less transparency turns the light off and flattens the edge', () => {
  const reduced = rules(GLASS).filter(([selector]) => selector.includes('[data-transparency="reduced"]'));
  assert.ok(reduced.some(([s, body]) => s.includes('.composer-glow') && /display:\s*none/.test(body)));
  assert.ok(reduced.some(([s, body]) => s.includes('::before') && /content:\s*none/.test(body)));
  assert.ok(reduced.some(([, body]) => /--glass-edge:/.test(body)));
  // Every gated light rule names it among the states that turn the light off.
  for (const [selector] of rules(GLASS).filter(([s]) => s.includes('[data-motion="full"]:not('))) assert.ok(selector.includes('[data-transparency="reduced"]'), selector);
});

test('no row of items blurs per item: table cells, chips and buttons share a surface or are opaque', () => {
  const perItem = rules(APP).filter(([selector, body]) => /(^|[\s,>])(th|td)\b|\.chip\b|\.btn\b|\.swatch\b/.test(selector) && /backdrop-filter:\s*(?!none)/.test(body));
  assert.deepEqual(
    perItem.map(([s]) => s),
    []
  );
});

test('a popover does not fade itself: it would cut the menu inside it off from the blur behind', () => {
  const own = rules(APP).filter(([selector, body]) => /^\.popover(\.leaving)?$/.test(selector) && /animation:/.test(body));
  assert.ok(own.length >= 1);
  for (const [, body] of own) {
    const name = body.match(/animation:\s*([\w-]+)/)![1]!;
    const frames = APP.match(new RegExp(`@keyframes ${name}\\s*\\{([^@]*?\\}\\s*)\\}`));
    assert.ok(frames, `no keyframes ${name}`);
    assert.ok(!/opacity/.test(frames[1]!), `${name} fades the popover`);
  }
});
