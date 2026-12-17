import assert from 'node:assert/strict';
import test from 'node:test';
import { opensByItself, SCREEN_NOTE, screenOffered } from './agent-screen-model';

test('the screen is offered only while the machine runs', () => {
  assert.equal(screenOffered({ state: 'running' }), true);
  for (const state of ['none', 'stopped', 'building', 'unavailable'] as const) assert.equal(screenOffered({ state }), false);
  assert.equal(screenOffered({ state: 'error', message: 'x' }), false);
});

test('it opens by itself only with the setting on, once', () => {
  assert.equal(opensByItself({ state: 'running' }, false, false), false);
  assert.equal(opensByItself({ state: 'running' }, true, false), true);
  assert.equal(opensByItself({ state: 'running' }, true, true), false);
  assert.equal(opensByItself({ state: 'stopped' }, true, false), false);
});

test('a live panel says it is view only', () => {
  assert.match(SCREEN_NOTE.live, /View only/);
  assert.equal(SCREEN_NOTE.closed, '');
});
