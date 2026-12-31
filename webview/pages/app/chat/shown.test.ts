import assert from 'node:assert/strict';
import test from 'node:test';
import type { Turn } from '../core/generated/ipc';
import { settledTurns } from './live-overlap';
import { applyEvent, state } from '../core/state';
import { asShown, CHAT_CHANGED, onDeleted, onShown, storedFor } from './shown';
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

test('a part drawn above a reply that failed twice stands for the stored reply, which goes once', () => {
  const at = (index: number, role: Turn['role'], from: number[]): Turn => ({ index, role, time: null, rating: 0, at: from, parts: from.map((m) => ({ kind: 'text', text: `from ${m}` })) });
  // The reply failed after message 1, went on from message 2 and failed again after message 3.
  const stored = [at(0, 'user', [0]), at(3, 'assistant', [1, 2, 3])];
  const drawn = settledTurns(stored, 2).map((t) => t.index);
  assert.deepEqual(drawn, [0, 1]);
  assert.deepEqual(storedFor(stored, drawn), stored.map(asShown));
  assert.deepEqual(storedFor(stored, [1, 3]), [asShown(stored[1]!)]);
  assert.deepEqual(storedFor(stored, [4]), []);
});

test('a failed reply leaves the screen once a message of its chat was deleted, and only then', async () => {
  for (const conversationId of ['failed', 'other', 'running']) applyEvent({ type: 'text', conversationId, text: 'Half' });
  for (const conversationId of ['failed', 'other']) applyEvent({ type: 'error', conversationId, message: 'The connection broke off' });
  await onDeleted(Promise.reject(CHAT_CHANGED), 'failed').catch(() => {});
  assert.ok(state.live.has('failed'), 'the deletion was refused');
  assert.equal(await onDeleted(Promise.resolve(2), 'failed'), 2);
  assert.ok(!state.live.has('failed'));
  await onDeleted(Promise.resolve(), 'running');
  assert.deepEqual([...state.live.keys()], ['other', 'running']);
  state.live.clear();
});
