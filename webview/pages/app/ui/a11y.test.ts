import assert from 'node:assert/strict';
import test from 'node:test';
import { iconOnlyLabel, menuRoleFor } from './a11y';

const node = (tag: string, classes: string, more: { type?: string; role?: string } = {}) => ({ tag, classes: classes.split(' ').filter(Boolean), ...more });

test('a menu, its submenus, entries, separators and headings get their roles', () => {
  assert.equal(menuRoleFor(node('div', 'menu')), 'menu');
  assert.equal(menuRoleFor(node('div', 'menu slash-menu')), 'menu');
  assert.equal(menuRoleFor(node('div', 'flyout open')), 'menu');
  assert.equal(menuRoleFor(node('BUTTON', 'menu-item')), 'menuitem');
  assert.equal(menuRoleFor(node('button', 'menu-item has-sub active')), 'menuitem');
  assert.equal(menuRoleFor(node('div', 'menu-sep')), 'separator');
  assert.equal(menuRoleFor(node('div', 'menu-heading')), 'presentation');
});

test('a switch in a menu is a checkable entry, and its label row steps aside', () => {
  assert.equal(menuRoleFor(node('input', 'switch', { type: 'checkbox', role: 'switch' })), 'menuitemcheckbox');
  assert.equal(menuRoleFor(node('label', 'menu-item static')), 'none');
  // Other fields in a menu (a search box) keep their own role.
  assert.equal(menuRoleFor(node('input', 'input', { type: 'text' })), null);
});

test('an author’s own role and unrelated elements are left alone', () => {
  assert.equal(menuRoleFor(node('button', 'menu-item', { role: 'option' })), null);
  assert.equal(menuRoleFor(node('span', 'grow')), null);
});

test('an icon-only button is named by its title', () => {
  const svg = { textContent: '' };
  assert.equal(iconOnlyLabel('button', { class: 'icon-btn', title: 'Delete' }, [svg]), 'Delete');
  assert.equal(iconOnlyLabel('button', { title: 'Bookmarks (3)' }, [[svg, null, false]]), 'Bookmarks (3)');
});

test('a button with text, its own label, or no title is not given one', () => {
  const svg = { textContent: '' };
  assert.equal(iconOnlyLabel('button', { title: 'Save the file' }, [svg, 'Save']), null);
  assert.equal(iconOnlyLabel('button', { title: 'Count' }, [svg, { textContent: '3' }]), null);
  assert.equal(iconOnlyLabel('button', { title: 'Delete', 'aria-label': 'Remove' }, [svg]), null);
  assert.equal(iconOnlyLabel('button', { class: 'icon-btn' }, [svg]), null);
  assert.equal(iconOnlyLabel('a', { title: 'Open' }, [svg]), null);
});
