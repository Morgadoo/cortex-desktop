/**
 * A chat opened while its turn runs draws the turn's steps once: from the live view, not also
 * from the copy the backend saved after each step (the repeated transcript of the R6.6 run).
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import { settledTurns } from './live-overlap';

const user = { role: 'user' as const, id: 'u' };
const step = (id: string) => ({ role: 'assistant' as const, id });

test("a running turn's saved steps are left to the live view", () => {
  const turns = [user, step('a1'), { role: 'user' as const, id: 'u2' }, step('s1'), step('s2')];
  assert.deepEqual(
    settledTurns(turns, true).map((t) => t.id),
    ['u', 'a1', 'u2']
  );
});

test('without a live reply, or once it ended, every stored turn is drawn', () => {
  const turns = [user, step('a1')];
  assert.equal(settledTurns(turns, false), turns);
  // A turn that just started: the last stored turn is the message that started it.
  assert.deepEqual(settledTurns([user], true), [user]);
});

test('a chat with no message of the user keeps its turns', () => {
  const turns = [step('run')];
  assert.deepEqual(settledTurns(turns, true), turns);
});
