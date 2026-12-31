import test from 'node:test';
import assert from 'node:assert/strict';
import { type Source, attachOnce, carriedBy, searchSource } from './carried';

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

test('a text attached from two places is there once, with both names and sources', () => {
  const list: { name: string; text: string; from?: Source }[] = [{ name: 'notes.txt', text: 'said' }];
  attachOnce(list, { name: 'Chat: A', text: 'said', from: { chats: ['a'] } });
  attachOnce(list, { name: 'Chat: B', text: 'said', from: { chats: ['b'] } });
  attachOnce(list, { name: 'Page: C', text: 'said', from: { outside: true } });
  attachOnce(list, { name: 'Chat: A', text: 'said', from: { chats: ['a'] } });
  attachOnce(list, { name: 'Chat: A', text: 'more', from: { chats: ['a'] } });
  assert.deepEqual(list, [
    { name: 'notes.txt', text: 'said' },
    { name: 'Chat: A · Chat: B · Page: C', text: 'said', from: { chats: ['a', 'b'], outside: true } },
    { name: 'Chat: A', text: 'more', from: { chats: ['a'] } },
  ]);
});

test('search results come from their chats, the web and libraries', () => {
  const card = (kind: string, target: string) => ({ kind, target });
  assert.deepEqual(searchSource([card('chat', 'c1'), card('knowledge', 'p1')]), { chats: ['c1'], outside: false });
  assert.deepEqual(searchSource([card('web', 'https://a.example')]), { chats: [], outside: true });
  assert.deepEqual(searchSource([card('library', 'l1'), card('chat', 'c2')]), { chats: ['c2'], outside: true });
});
