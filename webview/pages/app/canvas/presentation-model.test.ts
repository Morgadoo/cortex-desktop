import assert from 'node:assert/strict';
import test from 'node:test';
import { counter, moveForKey, panelMove, slideLabel, step } from './presentation-model';

test('keys move between slides and Escape leaves', () => {
  for (const key of ['ArrowRight', 'ArrowDown', 'PageDown', ' ', 'Enter']) assert.equal(moveForKey(key), 'next');
  for (const key of ['ArrowLeft', 'ArrowUp', 'PageUp', 'Backspace']) assert.equal(moveForKey(key), 'previous');
  assert.equal(moveForKey('Home'), 'first');
  assert.equal(moveForKey('End'), 'last');
  assert.equal(moveForKey('Escape'), 'leave');
  assert.equal(moveForKey('a'), null);
  // In the panel, only the arrows and Home/End.
  assert.equal(panelMove('ArrowRight'), 'next');
  assert.equal(panelMove('End'), 'last');
  assert.equal(panelMove(' '), null);
  assert.equal(panelMove('Escape'), null);
});

test('moves stay inside the deck', () => {
  // Slide 2 of 4, right arrow twice: slide 4.
  assert.equal(step(step(1, 4, 'next'), 4, 'next'), 3);
  assert.equal(step(3, 4, 'next'), 3);
  assert.equal(step(0, 4, 'previous'), 0);
  assert.equal(step(2, 4, 'first'), 0);
  assert.equal(step(0, 4, 'last'), 3);
  assert.equal(step(0, 0, 'next'), 0);
});

test('labels count from one', () => {
  assert.equal(slideLabel(0, 4), 'Slide 1 of 4');
  assert.equal(counter(3, 4), '4 / 4');
});
