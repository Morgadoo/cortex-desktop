import test from 'node:test';
import assert from 'node:assert/strict';
import { type Source, attachOnce, carriedBy } from './carried';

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

test('two documents without a text are two, and the same one is one', () => {
  const document = (documentId: string) => ({ name: documentId, text: '', document: { libraryId: 'l', documentId }, from: { outside: true } });
  const list = [document('a')];
  for (const added of [document('b'), document('a')]) attachOnce(list, added);
  assert.deepEqual(
    list.map((file) => file.name),
    ['a', 'b']
  );
  const said = carriedBy(list);
  assert.ok(said.every((one) => one.outside && one.text));
  assert.notEqual(said[0]!.text, said[1]!.text);
});
