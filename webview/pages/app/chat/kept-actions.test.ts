/** The buttons under a message stay while it is the same message, and never pass to another one. */
import assert from 'node:assert/strict';
import test from 'node:test';
import type { Turn } from '../core/api';
import { FakeElement, installFakeDom } from '../../../testing/fake-dom';
import { h } from '../ui/h';
import { drawActions, withActions } from './kept-actions';

installFakeDom();
const body = new FakeElement('body');
const page = Object.assign(document, { body, activeElement: body }) as unknown as { activeElement: unknown };
Object.defineProperty(FakeElement.prototype, 'children', {
  get(this: FakeElement) {
    return this.childNodes;
  },
});
Object.assign(FakeElement.prototype, {
  focus(this: FakeElement) {
    page.activeElement = this;
  },
  closest(this: FakeElement) {
    let at: FakeElement | null = this;
    while (at && !at.classList.contains('turn')) at = at.parentNode;
    return at;
  },
});

const turn = (over: Partial<Turn> = {}) => ({ role: 'assistant', index: 3, time: 't', rating: 0, parts: [{ kind: 'text', text: 'Hello' }], ...over }) as Turn;
const did: string[] = [];
/** A drawing of `of`, whose one button says what it was drawn with. */
function draw(last: HTMLElement | undefined, of: Turn, says: string | null = 'rate') {
  const el = h('div', { class: 'turn' }, h('p', {}, 'what it says'));
  return withActions(last, el, of, 'turn-actions', () => (says === null ? null : { rate: h('button', { title: says, onclick: () => did.push(says) }) }));
}
const row = (el: HTMLElement) => el.children[el.children.length - 1] as HTMLElement;
const button = (el: HTMLElement) => row(el).children[0] as HTMLElement;

test('the same message keeps its button, which does and shows what the last drawing says, over new words', () => {
  did.length = 0;
  const first = draw(undefined, turn());
  const [kept, words] = [button(first), first.children[0]];
  const again = draw(first, turn({ rating: 1 }), 'take back');
  assert.equal(again, first);
  assert.equal(button(again), kept);
  assert.notEqual(again.children[0], words);
  assert.equal(again.children.length, 2);
  assert.equal(kept.getAttribute('title'), 'take back');
  (kept.onclick as () => void)();
  assert.deepEqual(did, ['take back']);
});

test('another place, time, text or writer is another message, with buttons of its own', () => {
  for (const other of [{ index: 5 }, { time: 'later' }, { time: null }, { parts: [{ kind: 'text', text: 'Hello.' }] }, { role: 'user' }] as Partial<Turn>[]) {
    const first = draw(undefined, turn());
    const next = draw(first, turn(other));
    assert.notEqual(next, first, JSON.stringify(other));
    assert.notEqual(button(next), button(first), JSON.stringify(other));
  }
});

test('a message whose place an editor took is drawn whole again', () => {
  const first = draw(undefined, turn());
  const kept = button(first);
  first.replaceChildren(h('div', { class: 'edit-box' }));
  const next = draw(first, turn());
  assert.notEqual(next, first);
  assert.notEqual(button(next), kept);
});

test('hidden buttons stay for the press, and give the keyboard back', () => {
  const first = draw(undefined, turn());
  const kept = button(first);
  kept.focus();
  draw(first, turn(), null);
  assert.equal(row(first).className, 'hidden');
  // As the browser does with the focus of what is hidden.
  page.activeElement = body;
  draw(first, turn(), null);
  draw(first, turn());
  assert.equal(row(first).className, 'turn-actions');
  assert.equal(button(first), kept);
  assert.equal(page.activeElement, kept);
});

test('the keyboard is not taken from where the person went meanwhile, nor given back twice', () => {
  const first = draw(undefined, turn());
  button(first).focus();
  draw(first, turn(), null);
  const box = new FakeElement('textarea');
  page.activeElement = box;
  draw(first, turn());
  assert.equal(page.activeElement, box);
  page.activeElement = body;
  draw(first, turn());
  assert.equal(page.activeElement, body);
});

test('a button can have its own row drawn again, without the message', () => {
  const first = draw(undefined, turn());
  let marked = false;
  const el = h('div', { class: 'turn' }, h('p', {}, 'what it says'));
  withActions(first, el, turn(), 'turn-actions', () => ({ rate: h('button', { title: marked ? 'Remove' : 'Mark' }) }));
  const words = first.children[0];
  marked = true;
  // One that is off the page by now has no row to draw.
  drawActions(h('button'));
  drawActions(button(first));
  assert.equal(button(first).getAttribute('title'), 'Remove');
  assert.equal(first.children[0], words);
});
