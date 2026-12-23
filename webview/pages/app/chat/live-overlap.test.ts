/**
 * A live reply's steps are drawn once: from the live view, not also from the copy the backend saved
 * after each step (the repeated transcript of the R6.6 run) or as the reply failed.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import type { Part } from '../core/api';
import { settledTurns } from './live-overlap';

const text = (words: string): Part => ({ kind: 'text', text: words });
const user = (index: number) => ({ role: 'user', parts: [text(`message ${index}`)], at: [index], index });
/** An assistant turn with a part from each message of `at`, which ends at message `index`. */
const reply = (at: number[], index = at[at.length - 1]!) => ({ role: 'assistant', parts: at.map((m) => text(`from ${m}`)), at, index });

test('the saved steps of the live reply are left to the live view', () => {
  const turns = [user(0), reply([1]), user(2), reply([3, 5], 6)];
  assert.deepEqual(settledTurns(turns, 3), turns.slice(0, 3));
  // Also those before guidance that joined it, which the live view shows too.
  assert.deepEqual(settledTurns([...turns, user(7), reply([8])], 3), turns.slice(0, 3));
});

test('what a reply had done before it went on stays on screen', () => {
  // A step (messages 1 and 2) before the failure; Continue began at message 3.
  const turns = [user(0), reply([1, 1, 3, 5], 6)];
  assert.deepEqual(settledTurns(turns, 3), [user(0), reply([1, 1], 2)]);
});

test('without a live reply, or before its request is saved, every stored turn is drawn', () => {
  const turns = [user(0), reply([1])];
  assert.equal(settledTurns(turns, undefined), turns);
  // A turn that just started: the last stored turn is the message that started it.
  assert.equal(settledTurns([user(0)], 1).length, 1);
  // A message on its way is in no stored copy yet.
  assert.deepEqual(settledTurns([user(0), user(-1)], 1), [user(0), user(-1)]);
});

test('a chat with no message of the user leaves the running reply to the live view too', () => {
  assert.deepEqual(settledTurns([reply([0])], 0), []);
});
