import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import test from 'node:test';

const read = (file) => readFileSync(new URL(`../${file}`, import.meta.url), 'utf8');
const guide = read('docs/design-system.md');
const app = 'webview/pages/app';

test('the design index covers every shared factory and links a real call site', () => {
  assert.ok(read('AGENTS.md').includes('docs/design-system.md'));
  const factories = Array.from(read(`${app}/ui/ui.ts`).matchAll(/^export function (\w+)/gm), (m) => m[1]);
  const rows = [...guide.matchAll(/^\| `(\w+)` \|.*\| `([\w/-]+\.ts)` \|$/gm)];
  assert.ok(factories.length > 0);
  assert.deepEqual(rows.map((m) => m[1]).sort(), factories.sort());
  const specimen = read('scripts/design-system/catalog.ts');
  for (const name of factories) assert.match(specimen, new RegExp(`\\bui\\.${name}\\(`), name);
  for (const [, name, file] of rows) assert.match(read(`${app}/${file}`), new RegExp(`\\b${name}\\(`), file);
});

test('the design guide refers to defined tokens and existing local files', () => {
  const css = read('webview/static/styles/tokens.css');
  for (const [, token] of guide.matchAll(/`(--[\w-]+)`/g)) assert.ok(css.includes(`${token}:`), token);
  for (const [, file] of guide.matchAll(/\]\(\.\.\/([^)]+)\)/g)) assert.ok(existsSync(new URL(`../${file}`, import.meta.url)), file);
});

test('a button keeps its icon in the colour of its words inside a coloured card', () => {
  const file = 'ui/design-system-components.css';
  assert.match(read(`webview/styles/app/${file}`), /^\.btn > \.icon \{[^}]*color: inherit;/m);
  // A card's own `.card .icon` is as specific, so the shared rule wins only by coming later.
  const order = read('webview/styles/app/order.txt').split('\n');
  assert.ok(order.indexOf(file) > order.indexOf('chat/composer.css') && order.includes('chat/composer.css'));
});
