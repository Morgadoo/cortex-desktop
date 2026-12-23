import assert from 'node:assert/strict';
import test from 'node:test';
import { fromOlder, saveOf } from './app-storage-protocol';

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
