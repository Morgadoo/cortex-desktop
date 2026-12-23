import assert from 'node:assert/strict';
import test from 'node:test';
import { popoverSide } from './overlay';

test('a menu opens on the side asked for while it fits there', () => {
  assert.equal(popoverSide({ top: 700, bottom: 800 }, 400, 900, 'above'), 'above');
  assert.equal(popoverSide({ top: 40, bottom: 70 }, 400, 900, 'below'), 'below');
});

test('otherwise it takes the side with more room, instead of covering what opened it', () => {
  assert.equal(popoverSide({ top: 260, bottom: 350 }, 450, 900, 'above'), 'below');
  assert.equal(popoverSide({ top: 700, bottom: 800 }, 400, 900, 'below'), 'above');
  assert.equal(popoverSide({ top: 500, bottom: 560 }, 800, 900, 'below'), 'above');
});
