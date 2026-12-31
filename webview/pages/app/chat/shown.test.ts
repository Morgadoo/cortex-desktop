import assert from 'node:assert/strict';
import test from 'node:test';
import type { Turn } from '../core/generated/ipc';
import { asShown, CHAT_CHANGED, onShown } from './shown';
import { setComposer } from './composer/current';
import { viewCache } from './views';

const turn = (time: string | null): Turn => ({
  index: 2,
  role: 'user',
  time,
  rating: 0,
  parts: [
    { kind: 'text', text: 'Name ' },
    { kind: 'notice', text: 'A note' },
    { kind: 'text', text: 'a bird' },
  ],
});

test('a message goes with its number, its time as it was saved and its text', () => {
  assert.deepEqual(asShown(turn('2026-12-31T10:00:00.123456789Z')), { index: 2, time: '2026-12-31T10:00:00.123456789Z', text: 'Name  a bird' });
  assert.deepEqual(asShown(turn(null)), { index: 2, time: null, text: 'Name  a bird' });
});

test('the chat is loaded again only when it has changed, and the failure is passed on', async () => {
  let loaded = 0;
  const kept: string[] = [];
  setComposer({ putBack: (id: string, text: string) => kept.push(id, text) } as never);
  viewCache.chat = { refresh: async () => void loaded++ } as unknown as typeof viewCache.chat;
  const failure = (e: unknown, typed = '') =>
    onShown(Promise.reject(e), 'c', typed).then(
      () => 'nothing',
      (again: unknown) => again
    );
  assert.equal(await failure('Wait for the reply to finish.', 'typed'), 'Wait for the reply to finish.');
  assert.equal(loaded, 0);
  assert.equal(await failure(CHAT_CHANGED), CHAT_CHANGED);
  assert.equal(loaded, 1);
  assert.deepEqual(kept, []);
  assert.equal(await failure(CHAT_CHANGED, 'typed'), CHAT_CHANGED);
  assert.deepEqual(kept, ['c', 'typed']);
  assert.equal(await onShown(Promise.resolve(3)), 3);
  viewCache.chat = null;
});
