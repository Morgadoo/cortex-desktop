/** What is drawn again between a press and its release is the same control, and does what the last drawing says. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { type FakeElement, installFakeDom } from '../../../testing/fake-dom';
import { h } from './h';
import { KeptBar, KeptRow, pressed, Rows } from './kept-row';

installFakeDom();

const made = () => {
  const el = h('div');
  const row = new KeptRow(el);
  return { row, shown: () => (el as unknown as FakeElement).childNodes as FakeElement[] };
};
const button = (title: string, label = title, onclick: (e: Event) => void = () => {}) => h('button', { title, onclick }, label);

test('a control stays the same element, shows what changed and does what the last drawing says', () => {
  const { row, shown } = made();
  const did: string[] = [];
  row.update({ model: button('Model', 'One', () => did.push('first chat')) });
  const [before] = shown();
  row.update({ model: button('Model', 'Two', () => did.push('second chat')) });
  assert.equal(shown()[0], before);
  assert.equal(before!.textContent, 'Two');
  before!.onclick!();
  assert.deepEqual(did, ['second chat']);
});

test('a translation and the marks of an open menu stay until the drawing itself says something else', () => {
  const { row, shown } = made();
  row.update({ add: button('Add', 'Add') });
  const [add] = shown();
  const words = add!.childNodes[0]!;
  words.textContent = 'Adicionar';
  add!.setAttribute('title', 'Adicionar');
  add!.setAttribute('aria-expanded', 'true');
  row.update({ add: button('Add', 'Add') });
  assert.equal(add!.childNodes[0], words);
  assert.deepEqual([add!.textContent, add!.getAttribute('title'), add!.getAttribute('aria-expanded')], ['Adicionar', 'Adicionar', 'true']);
  row.update({ add: h('button', { disabled: 'true' }, 'More') });
  assert.deepEqual([add!.textContent, add!.getAttribute('title'), add!.getAttribute('disabled')], ['More', null, 'true']);
  row.update({ add: button('Add') });
  assert.equal(add!.getAttribute('disabled'), null);
});

test('one that comes or goes leaves the others where they are, and another name is another control', () => {
  const { row, shown } = made();
  row.update({ add: button('Add'), send: button('Send') });
  const [add, send] = shown();
  row.update({ add: button('Add'), mode: button('Mode'), private: null, stop: button('Stop') });
  assert.deepEqual(
    shown().map((e) => e.textContent),
    ['Add', 'Mode', 'Stop']
  );
  assert.equal(shown()[0], add);
  assert.ok(!shown().includes(send!));
});

test('a handler finds the control that is on the page, not the one it was made with', () => {
  const { row, shown } = made();
  const at: unknown[] = [];
  const draw = () => row.update({ add: button('Add', 'Add', (e) => at.push(pressed(e))) });
  draw();
  draw();
  shown()[0]!.onclick!({ currentTarget: shown()[0] });
  assert.deepEqual(at, [shown()[0]]);
});

test('the keyboard goes on where the bar says only when the control with the focus is gone', () => {
  const page = document as unknown as { activeElement: unknown };
  const bar = h('div');
  let lost = 0;
  const kept = new KeptBar(bar, ['left', 'right'], () => lost++);
  kept.update({ add: button('Add') }, { send: button('Send') });
  const [left, right] = (bar as unknown as FakeElement).childNodes as FakeElement[];
  page.activeElement = left!.childNodes[0];
  kept.update({ add: button('Add') }, { stop: button('Stop') });
  assert.equal(lost, 0);
  page.activeElement = right!.childNodes[0];
  const gone = right!.childNodes[0];
  kept.update({ add: button('Add') }, { send: button('Send') });
  assert.ok(!right!.contains(gone));
  assert.equal(lost, 1);
  page.activeElement = undefined;
});

test('a mark that comes or goes in a row leaves its title and its button, which do what the last drawing says', () => {
  const { row, shown } = made();
  const did: string[] = [];
  const chat = (unread: boolean, says: string) =>
    h('div', { class: 'conv-link' }, h('button', { class: 'conv-title' }, 'Plants'), unread ? h('span', { class: 'unread-dot' }) : null, h('button', { class: 'icon-btn', onclick: () => did.push(says) }));
  row.update({ chat: chat(false, 'first') });
  const [title, more] = shown()[0]!.childNodes as FakeElement[];
  row.update({ chat: chat(true, 'second') });
  const now = shown()[0]!.childNodes as FakeElement[];
  assert.deepEqual([now.length, now[0] === title, now[1]!.className, now[2] === more], [3, true, 'unread-dot', true]);
  more!.onclick!();
  row.update({ chat: chat(false, 'third') });
  assert.deepEqual([...shown()[0]!.childNodes], [title, more]);
  more!.onclick!();
  assert.deepEqual(did, ['second', 'third']);
});

test('a row of a long list is made again only when something it shows is different', () => {
  const { row, shown } = made();
  let count = 0;
  const draw = (title: string) => row.update({ chat: { fields: [title], make: () => (count++, button(title)) } });
  draw('One');
  const [chat] = shown();
  draw('One');
  assert.equal(count, 1);
  draw('Two');
  assert.deepEqual([count, shown()[0] === chat, chat!.textContent], [2, true, 'Two']);
});

test('the rows of a list go by what they act on, in the order given, and two alike are two', () => {
  const rows = new Rows();
  const named = h('div', { class: 'conv-link' });
  named.dataset.row = 'garden';
  rows.append(h('div', { class: 'sidebar-date old' }), named, h('div', { class: 'sidebar-date' }), { key: 'chats,a', fields: [], make: () => h('div') });
  assert.deepEqual(Object.keys(rows.controls), ['row,sidebar-date', 'row,garden', 'row,sidebar-date+', 'row,chats,a']);
});

test('the rows stay in the order given when what they act on is named by a whole number', () => {
  const rows = new Rows();
  rows.append(...['7', 'garden', '2'].map((key) => ({ key, fields: [], make: () => h('div') })));
  assert.deepEqual(Object.keys(rows.controls), ['row,7', 'row,garden', 'row,2']);
});
