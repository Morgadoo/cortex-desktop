import assert from 'node:assert/strict';
import test from 'node:test';
import { COLLAPSED_KEPT, opensInChat, withCollapsed } from './machine-screen-model';

test('the screen opens beside the steps while the machine runs, unless collapsed in this chat', () => {
  assert.equal(opensInChat({ hasMachine: true, running: true, collapsed: false }), true);
  assert.equal(opensInChat({ hasMachine: true, running: false, collapsed: false }), false);
  assert.equal(opensInChat({ hasMachine: true, running: true, collapsed: true }), false);
  assert.equal(opensInChat({ hasMachine: false, running: true, collapsed: false }), false);
});

test('a collapse is kept per chat, the most recent ones', () => {
  assert.deepEqual(withCollapsed(['a', 'b'], 'a', true), ['b', 'a']);
  assert.deepEqual(withCollapsed(['a', 'b'], 'a', false), ['b']);
  const many = Array.from({ length: COLLAPSED_KEPT }, (_, i) => `c${i}`);
  const kept = withCollapsed(many, 'new', true);
  assert.equal(kept.length, COLLAPSED_KEPT);
  assert.equal(kept[0], 'c1');
  assert.equal(kept[kept.length - 1], 'new');
});
