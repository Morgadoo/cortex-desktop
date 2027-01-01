/** A question about search results takes no text of a document or a chat with it. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { installFakeDom } from '../../../testing/fake-dom';
import type { Card } from './search-cards';

installFakeDom();
Object.assign(globalThis, { window: { __TAURI__: { core: { invoke: async () => [] } }, setTimeout, addEventListener: () => undefined } });
const { attachmentsOf, sourceOf } = await import('./search-cards');

const shown = { place: 'somewhere', snippet: 'SECRET' };
const cards: Card[] = [
  { kind: 'library', library: 'l1', document: 'd1', passage: 0, title: 'pay.txt', ...shown },
  { kind: 'library', library: 'l1', document: 'd1', passage: 3, title: 'pay.txt', ...shown },
  { kind: 'chat', id: 'c1', title: 'Pay', ...shown },
  { kind: 'web', url: 'https://example.org/a', title: 'A page', place: 'example.org', snippet: 'public' },
];

test('documents and chats go by reference, each once', () => {
  const [doc, chat, web, ...rest] = attachmentsOf(cards, 'pay');
  assert.deepEqual(doc, { name: 'pay.txt', text: '', document: { libraryId: 'l1', documentId: 'd1' } });
  assert.deepEqual([chat!.text, chat!.ref!.id], ['', 'c1']);
  assert.match(web!.text, /public/);
  assert.equal(rest.length, 0);
});

test('an answer is asked with ids alone', () => {
  assert.ok(!JSON.stringify(cards.map(sourceOf)).includes('SECRET'));
  assert.deepEqual(sourceOf(cards[2]!), { kind: 'chat', id: 'c1' });
});
