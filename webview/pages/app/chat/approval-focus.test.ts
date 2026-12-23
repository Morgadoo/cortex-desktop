/** Shift+Tab goes to the approval card only when nothing is typed. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { goesToCard } from './approval-focus';

const tab = { key: 'Tab', code: 'Tab', shiftKey: true, ctrlKey: false, altKey: false, metaKey: false };

test('Shift+Tab from an empty message box goes to the card, under either name of the key', () => {
  assert.ok(goesToCard(tab, ''));
  assert.ok(goesToCard({ ...tab, key: 'ISO_Left_Tab' }, ''));
});

test('the focus stays while the person is typing, and for other keys', () => {
  assert.ok(!goesToCard(tab, 'a'));
  assert.ok(!goesToCard(tab, ' '));
  assert.ok(!goesToCard({ ...tab, shiftKey: false }, ''));
  assert.ok(!goesToCard({ ...tab, ctrlKey: true }, ''));
});
