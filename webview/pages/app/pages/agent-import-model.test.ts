import assert from 'node:assert/strict';
import test from 'node:test';
import { toolsWith } from './agent-import-model';

test('an imported agent has only what the person gave it, and every tool only when asked for all', () => {
  const has = ['update_plan', 'remember'];
  assert.deepEqual(toolsWith(has, new Set(), false), has);
  assert.deepEqual(toolsWith(has, new Set(['email', 'remember']), false), ['update_plan', 'remember', 'email']);
  assert.deepEqual(toolsWith(has, new Set(['email']), true), []);
});
