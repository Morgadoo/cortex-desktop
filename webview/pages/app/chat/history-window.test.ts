import assert from 'node:assert/strict';
import test from 'node:test';
import type { Conversation, Turn } from '../core/generated/ipc';
import { HistoryWindow, matchTurn, readBack } from './history-window';
import { settledTurns } from './live-overlap';

const turn = (index: number): Turn => ({ index, role: index % 2 ? 'assistant' : 'user', parts: [{ kind: 'text', text: `Item ${index}` }], rating: 0, time: null });
const page = (end: number) => ({ turns: [turn(end - 2), turn(end - 1)], historyRevision: 'same', older: end - 2 || undefined }) as Conversation;

test('find reaches the oldest page, preserving absolute indices and stopping at the cursor', async () => {
  const c = page(6);
  const reads: number[] = [];
  const read = async (before: number) => {
    reads.push(before);
    return page(before);
  };
  await readBack(c, read, () => matchTurn(c.turns, 'ITEM 2') !== undefined);
  assert.deepEqual(reads, [4]);
  await readBack(c, read, () => false);
  assert.equal(matchTurn(c.turns, 'item 0'), 0);
  assert.deepEqual(reads, [4, 2]);
  assert.deepEqual(
    c.turns.map((t) => t.index),
    [0, 1, 2, 3, 4, 5]
  );
});

test('a different snapshot cannot overwrite the reader’s current version', async () => {
  const c = page(4);
  assert.equal(
    await readBack(
      c,
      async () => ({ ...page(2), historyRevision: 'edited' }),
      () => false
    ),
    false
  );
  assert.deepEqual(
    c.turns.map((t) => t.index),
    [2, 3]
  );
});

test('prepending variable heights keeps the same visible turn at the same offset', () => {
  const scroll = { style: {}, scrollTop: 140, getBoundingClientRect: () => ({ top: 0 }) };
  const window = new HistoryWindow(scroll as HTMLElement);
  const heights = [157, 90, 100, 120];
  const draw = (start: number) => (i: number) =>
    ({
      getBoundingClientRect: () => {
        const top = heights.slice(start, start + i).reduce((a, b) => a + b, 0) - scroll.scrollTop;
        return { top, bottom: top + heights[start + i]! };
      },
    }) as HTMLElement;
  window.render(page(4).turns, draw(2), 1, false);
  const anchor = window.anchor();
  assert.deepEqual(anchor, { index: 3, top: -40 });
  window.render([0, 1, 2, 3].map(turn), draw(0), 3, false);
  window.restore(anchor);
  assert.deepEqual(window.anchor(), anchor);
});

test('the row of an open editor is drawn however far it is from the message being read', () => {
  const window = new HistoryWindow({ style: {} } as HTMLElement);
  const turns = Array.from({ length: 100 }, (_, i) => turn(i));
  const editor = { querySelector: () => ({}) } as unknown as HTMLElement;
  const draw = (i: number) => (i === 2 ? editor : ({} as HTMLElement));
  Object.defineProperty(globalThis, 'document', { value: { createElement: () => ({ style: {} }) }, configurable: true });
  try {
    window.render(turns, draw, 2, false);
    assert.equal(window.render(turns, draw, 99, false)[2], editor);
  } finally {
    Reflect.deleteProperty(globalThis, 'document');
  }
});

test('windowed history leaves the streaming answer to the live slot until settlement', () => {
  const window = new HistoryWindow({ style: {} } as HTMLElement);
  const turns = Array.from({ length: 500 }, (_, i) => turn(i));
  const mounted: number[] = [];
  const draw = (i: number) => {
    mounted.push(i);
    return {} as HTMLElement;
  };
  Object.defineProperty(globalThis, 'document', { value: { createElement: () => ({ style: {} }) }, configurable: true });
  try {
    window.render(settledTurns(turns, 499), draw, 498, false);
    assert.equal(mounted[mounted.length - 1], 498);
    assert.ok(mounted.length < 20);
    turns[499]!.parts.push({ kind: 'text', text: 'final' });
    window.render(settledTurns(turns, undefined), draw, 499, false);
    assert.equal(mounted.filter((i) => i === 499).length, 1);
  } finally {
    Reflect.deleteProperty(globalThis, 'document');
  }
});
