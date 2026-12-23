import assert from 'node:assert/strict';
import test from 'node:test';
import { type Choice, choose, earlierVersions } from './live-app-choice';

const none: Choice = { latest: null, chosen: null };
const v1 = { id: 'a', version: 1, order: 1000 };
const v2 = { id: 'a', version: 2, order: 3000 };

test('only the newest card of a long chat runs', () => {
  assert.equal(choose(none, [v1, v2]).chosen, 'a@2');
});

test('a new version takes over, also from a card the person picked', () => {
  const picked = { ...choose(none, [v1, v2]), chosen: 'a@1' };
  assert.equal(choose(picked, [v1, v2]).chosen, 'a@1');
  assert.equal(choose(picked, [v1, v2, { id: 'a', version: 3, order: 5000 }]).chosen, 'a@3');
});

test('the newest card leaving the view does not start an older one', () => {
  const chosen = choose(none, [v1, v2]);
  assert.equal(choose(chosen, [v1]).chosen, 'a@2');
  assert.equal(choose(chosen, []).chosen, 'a@2');
});

test('a live card that becomes a saved one stays the same choice', () => {
  const live = choose(none, [{ id: 'a', version: 1, order: 1e9 }]);
  const saved = choose(live, [v1]);
  assert.equal(saved.chosen, 'a@1');
  assert.equal(choose(saved, [v1, v2]).chosen, 'a@2');
});

test('a regenerated reply in the same place runs its new version', () => {
  const chosen = choose(none, [v2]);
  assert.equal(choose(chosen, [{ id: 'a', version: 3, order: 3000 }]).chosen, 'a@3');
});

test('held apps stay stopped until picked', () => {
  const held = { ...choose(none, [v2]), chosen: null };
  assert.equal(choose(held, [v2]).chosen, null);
});

test('only a version with a later one of the same app is an earlier version', () => {
  const other = { id: 'b', version: 1, order: 2000 };
  assert.deepEqual([...earlierVersions([v1, other, v2], null)], [0]);
  assert.deepEqual([...earlierVersions([v1, other], null)], []);
  // The latest was seen and is not drawn now.
  assert.deepEqual([...earlierVersions([v1, other], v2)], [0]);
  // A card that does not know its version shows the current one.
  assert.deepEqual([...earlierVersions([{ id: 'a', version: 0, order: 500 }, v2], v2)], []);
});
