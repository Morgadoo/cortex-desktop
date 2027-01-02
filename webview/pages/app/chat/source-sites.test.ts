/** Which sites a reply got something from, and that only those are asked for their icon. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { byClass, FakeElement, installFakeDom } from '../../../testing/fake-dom';
import type { Part } from '../core/api';

installFakeDom();
const asked: unknown[] = [];
const invoke = (command: string, args: unknown) => {
  asked.push([command, args]);
  return Promise.resolve(null);
};
Object.assign(globalThis, {
  addEventListener: () => {},
  removeEventListener: () => {},
  matchMedia: () => ({ matches: false, addEventListener: () => {} }),
  window: globalThis,
  HTMLElement: FakeElement,
  Element: FakeElement,
  localStorage: { getItem: () => null, setItem: () => {} },
  __TAURI_INTERNALS__: { invoke },
});
Object.assign(document, { addEventListener: () => {}, querySelector: () => null, querySelectorAll: () => [], body: new FakeElement('body'), nodeType: 9, implementation: {} });

const { sourceSites } = await import('./source-sites');
const { decorateCitations } = await import('../ui/favicon');
const { sourcesOf } = await import('./turn-actions');

const tool = (name: string, args: Record<string, unknown>, output: unknown, isError = false): Part => ({ kind: 'tool', callId: name, name, arguments: args, output: typeof output === 'string' ? output : JSON.stringify(output), isError });
const sites = (...parts: Part[]) => [...sourceSites(parts)].filter((s) => !s.startsWith('http')).sort();

test('what a search found and a page that was opened are sources, and a link is not', () => {
  const link: Part = { kind: 'text', text: 'See [Other](https://other.example/a).' };
  const search = tool('web_search', { query: 'q' }, { results: [{ url: 'https://www.example.org/a' }, { url: 'https://example.net/b' }] });
  assert.deepEqual(sites(link), []);
  assert.deepEqual(sites(search, link), ['example.net', 'example.org']);
  const read = tool('browser__fetch', { url: 'https://example.org/a' }, { url: 'https://example.org/a', final_url: 'https://moved.example/a', content: 'https://inside.example' });
  assert.deepEqual(sites(read), ['example.org', 'moved.example']);
  assert.deepEqual(sites(tool('browser__fetch', { url: 'https://example.org/a' }, '{"url": "https://exam… cut')), ['example.org']);
});

test('a document counts with the address it was saved from', () => {
  const saved = 'Source: https://example.org/a\n\nSee https://inside.example';
  assert.deepEqual(sites(tool('read_document', {}, `# A (Energy), part 1 of 2\n\n${saved}`)), ['example.org']);
  assert.deepEqual(sites(tool('read_document', {}, `# A (Energy), part 2 of 2\n\n${saved}`)), []);
  assert.deepEqual(sites(tool('search_library', {}, { passages: [{ passage: 0, text: saved }] })), ['example.org']);
  assert.deepEqual(sites(tool('search_library', {}, { passages: [{ passage: 3, text: saved }] })), []);
  assert.deepEqual(
    sites(
      tool(
        'search_project',
        {},
        {
          results: [
            { kind: 'library', text: saved },
            { kind: 'chat', text: 'Source: https://chat.example' },
          ],
        }
      )
    ),
    ['example.org']
  );
  assert.deepEqual(sites(tool('feeds_read', {}, { feeds: [{ url: 'https://feed.example', items: [{ link: 'https://example.org/n' }] }] })), ['example.org']);
});

test('a call that failed, is not over or belongs to another tool gives no source', () => {
  const url = 'https://example.org/a';
  assert.deepEqual(sites(tool('browser__fetch', { url }, 'refused', true)), []);
  assert.deepEqual(sites({ kind: 'tool', callId: 'a', name: 'browser__fetch', arguments: { url }, output: null, isError: false }), []);
  assert.deepEqual(sites(tool('canvas', { url }, { url, results: [{ url }] })), []);
  assert.deepEqual(sites(tool('web_search', {}, { results: [null, 'x', { url: 'javascript:alert(1)' }, { url: 4 }] })), []);
  assert.deepEqual(sites(tool('web_search', {}, 'null')), []);
});

test('the sources a person sees are what the reply was given, never a link it only wrote', () => {
  const search = tool('web_search', { query: 'q' }, { results: [{ url: 'https://example.org/a', title: 'A' }] });
  const text: Part = { kind: 'text', text: '[A](https://example.org/a), [Same site](https://example.org/?q=secret) and [Other](https://other.example/a)' };
  const listed = (...parts: Part[]) => sourcesOf(parts).map((s) => [s.url, s.cited, s.site, s.page]);
  assert.deepEqual(listed(search, text), [['https://example.org/a', true, true, true]]);
  assert.deepEqual(listed(text), []);
  // A page named in a worker's report is listed, and not asked for anything.
  const report = tool('delegate', {}, { reports: [{ report: 'From https://other.example/a' }] });
  assert.deepEqual(listed(report, text), [['https://other.example/a', true, false, false]]);
  // One that could not be opened is no source.
  assert.deepEqual(listed(tool('browser__fetch', { url: 'https://example.org/b' }, 'refused', true)), []);
});

test('every link gets its letter, and only a source is asked for its icon', () => {
  const draw = (sources?: () => ReadonlySet<string>) => {
    asked.length = 0;
    const links = ['https://www.example.org/a', 'https://other.example/a'].map((href) => Object.assign(new FakeElement('a'), { href }));
    for (const a of links) Object.assign(a, { prepend: (node: FakeElement) => a.append(node) });
    decorateCitations({ querySelectorAll: () => links } as unknown as ParentNode, sources);
    assert.deepEqual(
      links.map((a) => byClass(a, 'cite-icon')[0]?.textContent),
      ['E', 'O']
    );
    return asked.map((call) => (call as [string, { host: string; source: boolean }])[1]);
  };
  assert.deepEqual(draw(), [
    { host: 'example.org', source: false },
    { host: 'other.example', source: false },
  ]);
  assert.deepEqual(
    draw(() => new Set(['example.org'])),
    [{ host: 'example.org', source: true }]
  );
});

test('the card of a link reads only the very page that the reply got, and shows any other address', async () => {
  const pages = sourceSites([tool('web_search', {}, { results: [{ url: 'https://example.org/a/' }] })]);
  const hover = async (href: string) => {
    asked.length = 0;
    const a = new FakeElement('a');
    const box = { left: 0, top: 0, bottom: 0, height: 0 };
    Object.assign(FakeElement.prototype, { getBoundingClientRect: () => box });
    Object.defineProperty(a, 'isConnected', { value: true });
    Object.assign(a, { href, matches: () => true, prepend: (node: FakeElement) => a.append(node) });
    decorateCitations({ querySelectorAll: () => [a] } as unknown as ParentNode, () => pages);
    a.fire('mouseenter');
    await new Promise((done) => setTimeout(done, 300));
    const card = byClass(document.body, 'cite-card')[0]!;
    const previews = asked.filter((call) => (call as string[])[0] === 'chat_link_preview').map((call) => (call as [string, { url: string }])[1].url);
    return { previews, text: byClass(card, 'cite-card-text')[0]?.textContent };
  };
  assert.deepEqual((await hover('https://example.org/a#part')).previews, ['https://example.org/a#part']);
  for (const href of ['https://example.org/a?q=secret', 'https://other.example/a']) assert.deepEqual(await hover(href), { previews: [], text: href });
});
