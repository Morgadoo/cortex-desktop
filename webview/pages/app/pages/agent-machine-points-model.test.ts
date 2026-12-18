import assert from 'node:assert/strict';
import test from 'node:test';
import type { RestorePoint } from '../core/generated/ipc';
import { AUTO_OPTIONS, autoNote, destroyNote, goBackBody, keepChoice, lowSpaceText, pointTitle, pointWhen, totalLine, TRIGGER_LABEL } from './agent-machine-points-model';

const point = (over: Partial<RestorePoint>): RestorePoint => ({ number: 1, name: '', trigger: 'manual', createdAt: '2026-12-18T10:30:00Z', bytes: 0, ...over });

test('a point is titled by its name, or by what made it', () => {
  assert.equal(pointTitle(point({ name: 'Before the upgrade' })), 'Before the upgrade');
  assert.equal(pointTitle(point({ trigger: 'beforeRestore' })), 'Before going back');
  assert.equal(pointTitle(point({ trigger: 'giveBack' })), TRIGGER_LABEL.giveBack);
  assert.equal(pointTitle(point({ trigger: 'beforeRun' })), 'Before the agent started');
  assert.equal(pointTitle(point({})), 'By you');
});

test('a point shows the day and time where the person is', () => {
  const at = new Date(2026, 11, 18, 9, 5);
  const shown = pointWhen(point({ createdAt: at.toISOString() }), 'en');
  assert.match(shown, /^12\/18\/2026 /);
  assert.match(shown, /9:05|09:05/);
  assert.equal(pointWhen(point({ createdAt: 'never' }), 'en'), '');
});

test('the total counts the points and adds their sizes', () => {
  assert.equal(totalLine([point({ bytes: 1_000_000 })]), '1 restore point, 1.0 MB in total');
  assert.equal(totalLine([point({ bytes: 1_000_000 }), point({ number: 2, bytes: 3_000_000 })]), '2 restore points, 4.0 MB in total');
});

test('going back says what is lost and that it can be undone', () => {
  const body = goBackBody('Ana', '12/18/2026 09:05');
  assert.match(body[0]!, /Ana’s machine goes back to how it was on 12\/18\/2026 09:05/);
  assert.match(body[0]!, /lost/);
  assert.match(body[1]!, /saved as a restore point first/);
});

test('destroying a machine says how many restore points go with it', () => {
  assert.equal(destroyNote(0), '');
  assert.equal(destroyNote(1), 'Its restore point is deleted too.');
  assert.equal(destroyNote(3), 'Its 3 restore points are deleted too.');
});

test('a full disk says how much is free and needed', () => {
  assert.equal(lowSpaceText(500_000_000, 1_073_741_824), 'Not enough free disk space: 500.0 MB free, 1.1 GB needed. Free some space or delete restore points, then try again.');
});

test('the automatic settings offer three moments and a few counts', () => {
  assert.deepEqual(
    AUTO_OPTIONS.map((o) => o.value),
    ['off', 'risky', 'everyRun']
  );
  for (const option of AUTO_OPTIONS) assert.ok(autoNote(option.value));
  assert.equal(keepChoice(5), 5);
  assert.equal(keepChoice(4), 5);
  assert.equal(keepChoice(99), 20);
});
