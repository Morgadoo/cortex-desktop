import assert from 'node:assert/strict';
import test from 'node:test';
import { hunkAt } from './hunks';

// One file's diff as `changes.ts` cuts it: three hunks, a note, the empty line that ends it.
const DIFF = ['@@ -1,2 +1,2 @@', ' a', '-b', '+B', '@@ -10,2 +10,3 @@', ' j', '+k', ' l', '@@ -20 +21 @@', '-t', '+T', '\\ No newline at end of file', ''];

test('the first, a middle and the last hunk, each with its own lines only', () => {
  assert.deepEqual(hunkAt(DIFF, 0), ['@@ -1,2 +1,2 @@', ' a', '-b', '+B']);
  assert.deepEqual(hunkAt(DIFF, 4), ['@@ -10,2 +10,3 @@', ' j', '+k', ' l']);
  assert.deepEqual(hunkAt(DIFF, 8), ['@@ -20 +21 @@', '-t', '+T', '\\ No newline at end of file']);
});

test('a line that is no hunk header gives none', () => {
  assert.equal(hunkAt(DIFF, 1), null);
  assert.equal(hunkAt(DIFF, 99), null);
  assert.equal(hunkAt([], 0), null);
});

test('a context line that is a single space is kept at the end', () => {
  assert.deepEqual(hunkAt(['@@ -1 +1 @@', '-a', '+b', ' '], 0), ['@@ -1 +1 @@', '-a', '+b', ' ']);
});
