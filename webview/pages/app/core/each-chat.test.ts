/** Deleting or restoring every chat: in order, one at a time, and a failure leaves only its own. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { eachChat } from './each-chat';

test('one chat that fails does not stop the others, and is named', async () => {
  let open = 0;
  const seen: string[] = [];
  const result = await eachChat(['a', 'b', 'c'], async (id) => {
    assert.equal(++open, 1, 'one at a time');
    await Promise.resolve();
    open--;
    seen.push(id);
    if (id === 'b') throw new Error('locked');
  });
  assert.deepEqual(seen, ['a', 'b', 'c']);
  assert.deepEqual(result, { done: ['a', 'c'], failed: ['b'] });
});

test('no chats, nothing done', async () => {
  assert.deepEqual(await eachChat([], () => Promise.reject(new Error('never'))), { done: [], failed: [] });
});
