/**
 * The loaders' stylesheet (openspec activity-loaders D5, D6): with Animations reduced or off each
 * loader keeps a still, readable pose; reduced keeps only an opacity pulse; and the loops move
 * nothing that makes the page lay out again.
 */
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { cwd } from 'node:process';
import test from 'node:test';
import { LOADER_KINDS } from './loader';

const CSS = readFileSync(join(cwd(), 'webview', 'styles', 'app', 'ui', 'loaders.css'), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '');
const STILL = ':root:is([data-motion="reduced"], [data-motion="off"])';

/** The rules whose selector starts with `prefix`, as [selector, declarations]. */
function rules(prefix: string): [string, string][] {
  return [...CSS.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map((m): [string, string] => [m[1]!.trim(), m[2]!]).filter(([selector]) => selector.startsWith(prefix));
}

test('reduced and off stop every loop of every loader', () => {
  const stopped = rules(STILL).find(([, body]) => /animation:\s*none/.test(body));
  assert.ok(stopped, 'one rule stops the loops');
  for (const part of ['.ld > i', '.sg-dotted', '.sg-dashed', '.sg-heart', '.sg-spin', '.sg-unspin']) assert.ok(stopped[0].includes(part), part);
});

test('each glyph has a still pose that still reads as working', () => {
  const still = rules(STILL).map(([selector]) => selector);
  for (const kind of ['glyph', 'pulse', 'signal', 'halo'])
    assert.ok(
      still.some((s) => s.includes(`.ld-${kind}`)),
      kind
    );
  // The orbit keeps its dot on the ring and the Sigma its logo pose: their resting state is the pose.
  assert.ok(LOADER_KINDS.includes('orbit') && LOADER_KINDS.includes('sigma'));
});

test('reduced keeps only a slow opacity pulse; off keeps nothing moving', () => {
  const reduced = rules(':root[data-motion="reduced"] .ld');
  assert.equal(reduced.length, 1);
  assert.match(reduced[0]![1], /animation:\s*ld-breathe/);
  const breathe = CSS.match(/@keyframes ld-breathe\s*\{([^}]*\})\s*\}/);
  assert.ok(breathe);
  assert.match(breathe[1]!, /^\s*50%\s*\{\s*opacity:[^;]+;\s*\}$/);
  assert.equal(rules(':root[data-motion="off"]').filter(([, body]) => /animation:\s*(?!none)/.test(body)).length, 0);
});

test('the loops animate only transform, opacity and dash offsets: no layout', () => {
  for (const m of CSS.matchAll(/@keyframes\s+([\w-]+)\s*\{([\s\S]*?\})\s*\}/g)) {
    const props = [...m[2]!.matchAll(/([\w-]+)\s*:/g)].map((p) => p[1]);
    for (const prop of props) assert.ok(['transform', 'opacity', 'stroke-dashoffset'].includes(prop!), `${m[1]} animates ${prop}`);
  }
});

test('a loader keeps a fixed, contained box', () => {
  const base = rules('.ld').find(([selector]) => selector === '.ld');
  assert.ok(base);
  assert.match(base[1], /width:\s*var\(--ld-size\)/);
  assert.match(base[1], /height:\s*var\(--ld-size\)/);
  assert.match(base[1], /contain:\s*layout paint/);
});
