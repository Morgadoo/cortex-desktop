import assert from 'node:assert/strict';
import test from 'node:test';
import { type Choice, choose, earlierVersions, notice } from './live-app-choice';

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

test('when the newest version is undone, the one before it runs again', () => {
  const chosen = choose(none, [v1, v2]);
  const back = choose(chosen, [v1], ['a@2']);
  assert.equal(back.chosen, 'a@1');
  assert.equal(choose(back, [v1], ['a@2']).chosen, 'a@1');
  const other = { id: 'b', version: 1, order: 500 };
  assert.equal(choose({ ...chosen, chosen: 'b@1' }, [other, v1], ['a@2']).chosen, 'b@1', 'a card the person picked goes on');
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

test('the version the person is playing goes on when a later one arrives', () => {
  const chosen = choose(none, [v1]);
  const newer = choose(chosen, [v1, v2], [], v1);
  assert.equal(newer.chosen, 'a@1');
  assert.equal(choose(newer, [v1, v2]).chosen, 'a@1', 'also after they stop');
  assert.equal(choose({ ...newer, chosen: 'a@2' }, [v1, v2]).chosen, 'a@2', 'until they pick the newer one');
  const other = { id: 'b', version: 1, order: 5000 };
  assert.equal(choose(chosen, [v1, other], [], v1).chosen, 'b@1', 'another app takes over as before');
});

test('the running copy says that a newer version waits, or that the app is being tested', () => {
  const chosen = choose(none, [v1]);
  assert.equal(notice(chosen, v1, false), null);
  assert.equal(notice(chosen, v1, true), 'testing');
  const newer = choose(chosen, [v1, v2], [], v1);
  assert.equal(notice(newer, v1, true), 'newer');
  assert.equal(notice(newer, v2, true), 'testing');
  assert.equal(notice(newer, undefined, true), null);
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
