import test from 'node:test';
import assert from 'node:assert/strict';
import { type Source, carriedBy, searchSource } from './carried';

test('a message says where each of its texts comes from, and nothing of the files of the person', () => {
  const file: { text: string; from?: Source } = { text: 'mine' };
  assert.deepEqual(carriedBy([file]), []);
  const forwarded = { text: 'said', from: { chats: ['c1'] } };
  const page = { text: 'page', from: { outside: true } };
  assert.deepEqual(carriedBy([forwarded, file, page]), [
    { text: 'said', chats: ['c1'], outside: false },
    { text: 'page', chats: [], outside: true },
  ]);
});

test('search results come from their chats, the web and libraries', () => {
  const card = (kind: string, target: string) => ({ kind, target });
  assert.deepEqual(searchSource([card('chat', 'c1'), card('knowledge', 'p1')]), { chats: ['c1'], outside: false });
  assert.deepEqual(searchSource([card('web', 'https://a.example')]), { chats: [], outside: true });
  assert.deepEqual(searchSource([card('library', 'l1'), card('chat', 'c2')]), { chats: ['c2'], outside: true });
});
