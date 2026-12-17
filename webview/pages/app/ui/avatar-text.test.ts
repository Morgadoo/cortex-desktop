/**
 * Every agent shows a proper avatar: its emoji when the system can draw it, its initial when
 * not (the empty boxes in the sidebar and on the agent page), and letters as they are.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import { avatarPrefix, avatarText } from './avatar-text';

const none = () => false;
const all = () => true;

test('an emoji the system cannot draw gives way to the initial', () => {
  assert.equal(avatarText('🔎', 'investigador', none), 'I');
  assert.equal(avatarText('🔎', 'Investigador', all), '🔎');
});

test('letters and an empty avatar need no emoji font', () => {
  assert.equal(avatarText('PF', 'Preenche Forms', none), 'PF');
  assert.equal(avatarText('', 'Preenche Forms', none), 'P');
  assert.equal(avatarText(undefined, ' ', none), '?');
});

test('before a name in plain text, an emoji that cannot be drawn is left out', () => {
  assert.equal(avatarPrefix('🔎', none), '');
  assert.equal(avatarPrefix('🔎', all), '🔎 ');
  assert.equal(avatarPrefix('', all), '');
});
