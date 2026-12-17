import assert from 'node:assert/strict';
import test from 'node:test';
import { controlButtons, CONTROL_STATE, countdownLine, escTwice, markAt, pausedLine } from './machine-control-model';

test('each state offers the buttons that fit it', () => {
  assert.deepEqual(
    controlButtons('agent').map((b) => b.request),
    ['take', 'pause']
  );
  assert.deepEqual(
    controlButtons('person').map((b) => b.request),
    ['giveBack']
  );
  assert.deepEqual(
    controlButtons('paused').map((b) => b.request),
    ['take', 'resume']
  );
  assert.match(CONTROL_STATE.person, /You have the machine/);
});

test('Esc twice within the gap, and only Esc', () => {
  const esc = escTwice(600);
  assert.equal(esc('Escape', 0), false);
  assert.equal(esc('Escape', 400), true);
  // A third press starts again.
  assert.equal(esc('Escape', 500), false);
  // Too slow.
  assert.equal(esc('Escape', 1200), false);
  // Another key between them breaks the pair.
  const other = escTwice(600);
  other('Escape', 0);
  other('a', 100);
  assert.equal(other('Escape', 200), false);
});

test('the countdown and the toast read as whole sentences', () => {
  assert.equal(countdownLine(4), 'Irreversible action in 4 seconds');
  assert.equal(countdownLine(1), 'Irreversible action in 1 second');
  assert.equal(pausedLine(0), '');
  assert.equal(pausedLine(2), 'Paused 2 agents.');
});

test('a machine point lands on the scaled screen', () => {
  // A 1280-wide machine drawn 640 wide, 10 px into the frame.
  const p = markAt(100, 50, 1280, { left: 110, top: 20, width: 640, height: 400 }, { left: 100, top: 20 });
  assert.deepEqual(p, { left: 60, top: 25 });
  assert.equal(markAt(1, 1, 0, { left: 0, top: 0, width: 0, height: 0 }, { left: 0, top: 0 }), null);
});
