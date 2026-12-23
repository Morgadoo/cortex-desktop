import assert from 'node:assert/strict';
import test from 'node:test';
import { fromOlder, saveOf, Writes } from './app-storage-protocol';

test('only a well-formed save is one', () => {
  const save = { copy: 'c', revision: 0, sequence: 1, values: { a: '1' } };
  assert.deepEqual(saveOf({ ...save, id: 'another-app' }), save);
  assert.equal(saveOf(null), null);
  assert.equal(saveOf({ ...save, revision: -1 }), null);
  assert.equal(saveOf({ ...save, values: { a: 1 } }), null);
  assert.equal(saveOf({ ...save, values: ['a'] }), null);
});

test('an older version says only that it tried to save', () => {
  assert.equal(fromOlder({ older: true }), true);
  assert.equal(saveOf({ older: true }), null);
  for (const other of [null, {}, { older: 'yes' }]) assert.equal(fromOlder(other), false);
});

const turn = () => new Promise((done) => setTimeout(done, 0));

test('a new copy of an app loads after the saves on their way, in whatever order they end', async () => {
  const writes = new Writes();
  const ends: (() => void)[] = [];
  const save = () => writes.add('counter', new Promise<void>((done) => ends.push(done)));
  const loads: string[] = [];
  writes.after('counter', () => loads.push('at once'));
  assert.deepEqual(loads, ['at once']);

  void save();
  void save();
  writes.after('counter', () => loads.push('panel'));
  writes.after('another', () => loads.push('another app'));
  // A save made later, by a copy still running, does not hold it back.
  void save();
  ends[1]!();
  await turn();
  assert.deepEqual(loads, ['at once', 'another app']);
  ends[0]!();
  await turn();
  assert.deepEqual(loads, ['at once', 'another app', 'panel']);
});

test('a save that fails does not keep a copy from loading', async () => {
  const writes = new Writes();
  const failed = writes.add('counter', Promise.reject(new Error('disk full')));
  let loaded = false;
  writes.after('counter', () => (loaded = true));
  assert.equal(
    await failed.then(
      () => 'saved',
      () => 'failed'
    ),
    'failed'
  );
  await turn();
  assert.equal(loaded, true);
});
