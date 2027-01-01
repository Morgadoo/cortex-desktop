/** An open editor belongs to one message, wherever that is in the chat, and to no other. */
import assert from 'node:assert/strict';
import test from 'node:test';
import type { Turn } from '../core/api';
import { FakeElement } from '../../../testing/fake-dom';
import { setComposer } from './composer/current';
import { followEdits, editedRow, edits } from './open-edits';
import { asShown } from './shown';

const turn = (index: number, text: string, time: string | null = `t${text}`) => ({ role: index % 2 ? 'assistant' : 'user', index, time, rating: 0, parts: [{ kind: 'text', text }] }) as unknown as Turn;
const back: string[] = [];
setComposer({ putBack: (id: string, text: string) => back.push(`${id}: ${text}`) } as never);
// What a toast asks of the page.
const silent: unknown = new Proxy(() => silent, { get: (_, k) => (k === Symbol.iterator ? [][Symbol.iterator] : k === Symbol.toPrimitive ? () => 0 : silent) });
Object.defineProperty(globalThis, 'document', { value: silent, configurable: true });
Object.defineProperty(globalThis, 'window', { value: silent, configurable: true });
Object.defineProperty(globalThis, 'ResizeObserver', {
  value: class {
    observe() {}
  },
  configurable: true,
});

function open(of: Turn, typed: string, was = 'was') {
  edits.clear();
  back.length = 0;
  const el = new FakeElement('div');
  edits.add({ chat: 'c', turn: of, el: el as never, area: { value: typed } as never, was });
  return el;
}

test('the editor follows its message when an earlier one is deleted', () => {
  const el = open(turn(4, 'mine'), 'typed');
  assert.equal(editedRow('c', turn(2, 'mine')), el);
  assert.equal(el.getAttribute('data-index'), '2');
});

test('the message now at its place, a changed one and one of another chat are not its message', () => {
  open(turn(4, 'mine'), 'typed');
  assert.equal(editedRow('c', turn(4, 'other')), undefined);
  assert.equal(editedRow('c', turn(4, 'other', 'tmine')), undefined);
  assert.equal(editedRow('c', turn(6, 'mine', 'later')), undefined);
  assert.equal(editedRow('d', turn(4, 'mine')), undefined);
});

test('where another version took the time away, the place counts', () => {
  const el = open(turn(4, 'mine'), 'typed');
  assert.equal(editedRow('c', turn(2, 'mine', null)), undefined);
  assert.equal(editedRow('c', turn(4, 'mine', null)), el);
  // It is then saved under the message as the program has it now.
  followEdits({ id: 'c', turns: [turn(4, 'mine', null)] });
  assert.deepEqual(asShown([...edits][0]!.turn), { index: 4, time: null, text: 'mine' });
});

test('what was typed for a message that is gone goes to the message box, once', () => {
  open(turn(4, 'mine'), 'typed');
  followEdits({ id: 'd', turns: [] });
  followEdits({ id: 'c', turns: [turn(6, 'x')], older: 6 });
  followEdits({ id: 'c', turns: [turn(2, 'mine')] });
  assert.equal([...edits][0]!.turn.index, 2); // Where it is written to.
  assert.deepEqual([back.length, edits.size], [0, 1]);
  followEdits({ id: 'c', turns: [turn(4, 'other')] });
  followEdits({ id: 'c', turns: [turn(4, 'other')] });
  assert.deepEqual(back, ['c: typed']);
});

test('an editor with nothing typed closes without a word', () => {
  open(turn(4, 'mine'), 'was');
  followEdits({ id: 'c', turns: [] });
  assert.deepEqual([back.length, edits.size], [0, 0]);
});
