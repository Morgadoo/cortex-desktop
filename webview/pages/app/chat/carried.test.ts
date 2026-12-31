import test from 'node:test';
import assert from 'node:assert/strict';
import { type Source, searchSource, sourcesOf } from './carried';

test('a message says which chats its text comes from, and whether others wrote it', () => {
  const file: { name: string; from?: Source } = { name: 'a.txt' };
  assert.deepEqual(sourcesOf([file]), { fromChats: [], fromOutside: false });
  const forwarded = { from: { chats: ['c1'] } };
  const page = { from: { outside: true } };
  assert.deepEqual(sourcesOf([forwarded, file, forwarded]), { fromChats: ['c1'], fromOutside: false });
  assert.deepEqual(sourcesOf([forwarded, page]), { fromChats: ['c1'], fromOutside: true });
});

test('search results come from their chats, the web and libraries', () => {
  const card = (kind: string, target: string) => ({ kind, target });
  assert.deepEqual(searchSource([card('chat', 'c1'), card('knowledge', 'p1')]), { chats: ['c1'], outside: false });
  assert.deepEqual(searchSource([card('web', 'https://a.example')]), { chats: [], outside: true });
  assert.deepEqual(searchSource([card('library', 'l1'), card('chat', 'c2')]), { chats: ['c2'], outside: true });
});
