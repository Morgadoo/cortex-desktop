import assert from 'node:assert/strict';
import test from 'node:test';
import { initialsOf } from './user-avatar';

test('the avatar shows the name’s initials, and nothing from the word “You”', () => {
  assert.equal(initialsOf('Ana'), 'A');
  assert.equal(initialsOf('ana maria silva'), 'AM');
  assert.equal(initialsOf('  Luís   Morgado '), 'LM');
  assert.equal(initialsOf('Émile'), 'É');
  assert.equal(initialsOf(''), '', 'no name: the person icon instead');
});
