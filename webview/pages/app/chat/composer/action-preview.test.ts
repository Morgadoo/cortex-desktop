import assert from 'node:assert/strict';
import test from 'node:test';
import { actionPreview } from './action-preview';

test('disabled, short and slash drafts stay out of IPC; only the last pause counts', (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'], now: 0 });
  let calls = 0;
  const preview = actionPreview(
    async () => {
      calls++;
    },
    () => {}
  );
  preview.schedule('a b c', false);
  preview.schedule('  one   two  ', true);
  preview.schedule('/open project Green', true);
  t.mock.timers.tick(500);
  assert.equal(calls, 0);
  preview.schedule('a b c', true);
  t.mock.timers.tick(249);
  preview.schedule('a b c d', true);
  t.mock.timers.tick(249);
  assert.equal(calls, 0);
  t.mock.timers.tick(1);
  assert.equal(calls, 1);
});

test('edits, dismissal and preference changes invalidate even an identical pending draft', (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'], now: 0 });
  const checks: (() => boolean)[] = [];
  const preview = actionPreview(
    async (_, current) => {
      checks.push(current);
    },
    () => {}
  );
  for (let n = 0; n < 3; n++) {
    preview.schedule('new note example', true);
    t.mock.timers.tick(250);
    assert.equal(checks[n]!(), true);
    if (n === 1) preview.dismiss();
  }
  assert.deepEqual(
    checks.map((f) => f()),
    [false, false, true]
  );
  preview.schedule('new note example', false);
  assert.ok(checks.every((f) => !f()));
});
