/** The icon string is also read from projects saved before the picker. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { matchingIcons, projectMark } from './project-icon';

test('default, legacy emoji, valid choices and unknown glyphs', () => {
  assert.equal(projectMark().name, 'folder');
  assert.equal(projectMark('🌿').emoji, '🌿');
  assert.equal(projectMark('glyph:book:blue').colour?.id, 'blue');
  assert.equal(projectMark('glyph:book:blue').name, 'book');
  assert.deepEqual(projectMark('glyph:unknown:invalid'), projectMark(''));
  assert.ok(matchingIcons(' BOOK ').includes('book'));
  assert.ok(!matchingIcons('book').includes('folder'));
});
