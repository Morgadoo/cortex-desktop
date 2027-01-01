/** What is drawn again between a press and its release is the same control, and does what the last drawing says. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { type FakeElement, installFakeDom } from '../../../testing/fake-dom';
import { h } from './h';
import { KeptBar, KeptRow, pressed } from './kept-row';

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
