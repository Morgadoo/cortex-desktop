import assert from 'node:assert/strict';
import test from 'node:test';
import { type MenuFocus, menuKey } from './menu-keys';

const at = (index: number, more: Partial<MenuFocus> = {}): MenuFocus => ({ index, count: 4, inSub: false, onSub: false, inText: false, ...more });

test('Escape closes the menu, wherever the focus is', () => {
  assert.deepEqual(menuKey('Escape', at(2)), { kind: 'close' });
  assert.deepEqual(menuKey('Escape', at(-1, { count: 0 })), { kind: 'close' });
  assert.deepEqual(menuKey('Escape', at(0, { inSub: true, inText: true })), { kind: 'close' });
});

test('the arrows move through the entries and wrap at the ends', () => {
  assert.deepEqual(menuKey('ArrowDown', at(0)), { kind: 'move', index: 1 });
  assert.deepEqual(menuKey('ArrowDown', at(3)), { kind: 'move', index: 0 });
  assert.deepEqual(menuKey('ArrowUp', at(0)), { kind: 'move', index: 3 });
  assert.deepEqual(menuKey('ArrowUp', at(2)), { kind: 'move', index: 1 });
  // From outside the entries (a search field in a submenu), down goes to the first.
  assert.deepEqual(menuKey('ArrowDown', at(-1)), { kind: 'move', index: 0 });
  assert.deepEqual(menuKey('ArrowUp', at(-1)), { kind: 'move', index: 3 });
});

test('Home and End go to the first and last entry, except in a text field', () => {
  assert.deepEqual(menuKey('Home', at(2)), { kind: 'move', index: 0 });
  assert.deepEqual(menuKey('End', at(1)), { kind: 'move', index: 3 });
  assert.equal(menuKey('Home', at(-1, { inText: true })), null);
});

test('→ opens a submenu from its row and ← leaves it', () => {
  assert.deepEqual(menuKey('ArrowRight', at(1, { onSub: true })), { kind: 'openSub' });
  assert.equal(menuKey('ArrowRight', at(1)), null);
  assert.deepEqual(menuKey('ArrowLeft', at(0, { inSub: true })), { kind: 'leaveSub' });
  assert.equal(menuKey('ArrowLeft', at(0)), null);
});

test('a text field keeps ← and → for its caret', () => {
  assert.equal(menuKey('ArrowLeft', at(-1, { inSub: true, inText: true })), null);
  assert.equal(menuKey('ArrowRight', at(-1, { onSub: true, inText: true })), null);
});

test('other keys and empty menus do nothing', () => {
  assert.equal(menuKey('a', at(0)), null);
  assert.equal(menuKey('Enter', at(0)), null);
  assert.equal(menuKey('ArrowDown', at(-1, { count: 0 })), null);
});
