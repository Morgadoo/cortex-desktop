import assert from 'node:assert/strict';
import test from 'node:test';
import { afterUndoWindow, type Timer, UNDO_MS } from './undo';

/** A clock the test moves by hand. */
function fakeTimer() {
  let next: { run: () => void; ms: number } | null = null;
  const timer: Timer = {
    set: (run, ms) => {
      next = { run, ms };
      return 1;
    },
    clear: () => {
      next = null;
    },
  };
  return { timer, fire: () => next?.run(), scheduled: () => next?.ms ?? null };
}

test('the Undo toast lasts about 8 seconds', () => {
  assert.equal(UNDO_MS, 8000);
});

test('a deletion runs once its Undo window is over', async () => {
  const clock = fakeTimer();
  let ran = 0;
  const pending = afterUndoWindow(() => ran++, UNDO_MS, clock.timer);
  assert.equal(clock.scheduled(), 8000);
  assert.equal(ran, 0, 'nothing is removed while Undo is offered');
  clock.fire();
  assert.equal(await pending.done, true);
  assert.equal(ran, 1);
  assert.equal(pending.undo(), false, 'too late to undo');
});

test('Undo cancels the deletion before it runs', async () => {
  const clock = fakeTimer();
  let ran = 0;
  const pending = afterUndoWindow(() => ran++, UNDO_MS, clock.timer);
  assert.equal(pending.undo(), true);
  assert.equal(clock.scheduled(), null, 'the timer is cleared');
  clock.fire();
  assert.equal(await pending.done, false);
  assert.equal(ran, 0);
  assert.equal(pending.undo(), false, 'a second Undo does nothing');
});
