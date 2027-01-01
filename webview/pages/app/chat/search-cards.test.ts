/** A question about search results takes no text of a document or a chat with it. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { installFakeDom } from '../../../testing/fake-dom';
import type { Card } from './search-cards';

installFakeDom();
Object.assign(globalThis, { window: { __TAURI__: { core: { invoke: async () => [] } }, setTimeout, addEventListener: () => undefined } });
const { attachmentsOf, sourceOf } = await import('./search-cards');
const { carriedBy } = await import('./carried');

const shown = { place: 'somewhere', snippet: 'SECRET' };
const cards: Card[] = [
  { kind: 'library', library: 'l1', document: 'd1', passage: 0, title: 'pay.txt', ...shown },
  { kind: 'library', library: 'l1', document: 'd1', passage: 3, title: 'pay.txt', ...shown },
  { kind: 'chat', id: 'c1', title: 'Pay', ...shown },
  { kind: 'web', url: 'https://example.org/a', title: 'A page', place: 'example.org', snippet: 'public' },
];

test('documents and chats go by reference, each once', () => {
  const [doc, chat, web, ...rest] = attachmentsOf(cards, 'pay');
  assert.deepEqual(doc, { name: 'pay.txt', text: '', document: { libraryId: 'l1', documentId: 'd1' }, from: { outside: true } });
  assert.deepEqual([chat!.text, chat!.ref!.id], ['', 'c1']);
  assert.match(web!.text, /public/);
  assert.equal(rest.length, 0);
});

test('a question about results says which of them others wrote', () => {
  const page: Card = { kind: 'knowledge', id: 'p1', title: 'Mine', ...shown };
  const outside = (...about: Card[]) => carriedBy(attachmentsOf(about, 'pay')).map((one) => one.outside);
  assert.deepEqual(outside(page), [false]);
  assert.deepEqual(outside(cards[3]!), [true]);
  assert.deepEqual(outside(page, cards[3]!), [true]);
  // The engine knows what a chat had read, and counts it when it fills the chat in.
  assert.deepEqual(outside(cards[0]!, cards[2]!), [true]);
});

test('an answer is asked with ids alone', () => {
  assert.ok(!JSON.stringify(cards.map(sourceOf)).includes('SECRET'));
  assert.deepEqual(sourceOf(cards[2]!), { kind: 'chat', id: 'c1' });
});
