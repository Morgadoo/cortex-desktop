/**
 * The motion system (openspec motion-and-streaming): the tokens each level sets, one definition
 * per `@keyframes` name in the app's stylesheet (a second one silently wins over the first), no
 * blanket "0.01ms !important" rule, and how the Animations setting resolves.
 */
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { cwd } from 'node:process';
import test from 'node:test';
import { resolveMotion } from './appearance';

const STATIC = join(cwd(), 'webview', 'static', 'styles');
const APP = join(cwd(), 'webview', 'styles', 'app');
const strip = (css: string) => css.replace(/\/\*[\s\S]*?\*\//g, '');
const TOKENS = strip(readFileSync(join(STATIC, 'tokens.css'), 'utf8'));

/** The app window's stylesheet: tokens.css (imported first) and every file under styles/app. */
function appSheets(): [string, string][] {
  const files = readdirSync(APP, { recursive: true, withFileTypes: true }).filter((e) => e.isFile() && e.name.endsWith('.css'));
  return [['tokens.css', TOKENS], ...files.map((e): [string, string] => [join(e.parentPath, e.name).slice(APP.length + 1), strip(readFileSync(join(e.parentPath, e.name), 'utf8'))])];
}

/** The declarations of the block whose selector is exactly `selector`. */
function block(selector: string): Map<string, string> {
  const at = TOKENS.indexOf(`${selector} {`);
  assert.ok(at >= 0, `tokens.css has no block ${selector}`);
  const body = TOKENS.slice(TOKENS.indexOf('{', at) + 1, TOKENS.indexOf('}', at));
  return new Map([...body.matchAll(/(--[\w-]+)\s*:\s*([^;]+);/g)].map((m) => [m[1]!, m[2]!.trim()]));
}

test('the motion tokens exist, and each reduced level lowers them', () => {
  const root = block(':root');
  for (const name of ['--dur-fast', '--dur', '--dur-exit', '--dur-slow', '--dur-text', '--ease', '--ease-out', '--ease-drawer', '--motion-distance']) assert.ok(root.has(name), name);
  assert.equal(root.get('--dur-slow'), '260ms');
  assert.equal(root.get('--dur-text'), '400ms');
  const reduced = block(':root[data-motion="reduced"]');
  assert.equal(reduced.get('--motion-distance'), '0');
  assert.equal(reduced.get('--dur-text'), '0ms');
  for (const name of ['--dur', '--dur-slow']) assert.ok(Number.parseInt(reduced.get(name)!, 10) <= 150, `${name} reduced is ${reduced.get(name)}`);
  const off = block(':root[data-motion="off"]');
  for (const name of ['--dur-fast', '--dur', '--dur-exit', '--dur-slow', '--dur-text']) assert.equal(off.get(name), '0ms', name);
});

test('each @keyframes name is defined once in the app stylesheet', () => {
  const seen = new Map<string, string>();
  const twice: string[] = [];
  for (const [file, css] of appSheets()) {
    for (const m of css.matchAll(/@keyframes\s+([\w-]+)/g)) {
      const first = seen.get(m[1]!);
      if (first) twice.push(`${m[1]} in ${first} and ${file}`);
      else seen.set(m[1]!, file);
    }
  }
  assert.deepEqual(twice, []);
});

test('nothing turns every animation off with !important: the levels do it through the tokens', () => {
  for (const [file, css] of appSheets()) assert.ok(!/animation-duration:\s*0\.01ms/.test(css), file);
});

test('Animations: Automático follows the system, the others are what they say', () => {
  assert.equal(resolveMotion('auto', false), 'full');
  assert.equal(resolveMotion('auto', true), 'reduced');
  assert.equal(resolveMotion(undefined, true), 'reduced');
  assert.equal(resolveMotion('full', true), 'full');
  assert.equal(resolveMotion('reduced', false), 'reduced');
  assert.equal(resolveMotion('off', false), 'off');
});
