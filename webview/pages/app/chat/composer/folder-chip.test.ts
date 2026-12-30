import test from 'node:test';
import assert from 'node:assert/strict';
import { byClass, byTag, installFakeDom } from '../../../../testing/fake-dom';
import { folderChip, folderLabel } from './folder-chip';

installFakeDom();

test("a folder's chip names it, says it is read only and can be taken off", () => {
  let taken = 0;
  const card = folderChip('/home/someone/Shopping list', () => taken++);
  assert.ok(card.classList.contains('chip'));
  assert.equal(card.title, '/home/someone/Shopping list');
  assert.equal(byClass(card, 'no-translate')[0]!.textContent, 'Shopping list');
  assert.equal(byTag(card, 'small')[0]!.textContent, 'Read only');
  byClass(card, 'chip-x')[0]!.fire('click');
  assert.equal(taken, 1);
});

test('the chip of a folder that the chat may change says so, with no words of reading only', () => {
  const card = folderChip('/home/someone/Notes', () => {}, { points: () => {}, readOnly: () => {} });
  assert.equal(byClass(card, 'attachment-details')[0]!.textContent, 'Can change');
  assert.equal(byTag(card, 'small').length, 0);
});

test('a sentence names a folder as its chip does, and by its path only when another has the same name', () => {
  const school = '/home/someone/School';
  assert.equal(folderLabel(school, [school, '/home/someone/Accounts']), 'School');
  assert.equal(folderLabel(school, [school, '/home/someone/old/School']), school);
});
