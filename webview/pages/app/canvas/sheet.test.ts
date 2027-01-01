/**
 * Sheets that calculate (change `sheet-formulas`): the grid shows values and edits formulas, a
 * change asks for new values, Escape puts a cell back, and a screen reader hears the value and
 * that it is a formula. The backend is a stand-in that answers with the values given here.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import { byClass, byTag, type FakeElement, installFakeDom } from '../../../testing/fake-dom';
import type { Part } from '../core/api';
import type { SheetCell, SheetValues } from '../core/generated/ipc';
import { renderSheetCard, splitSheets, toCsv } from './sheet';
import { columnName, errorReason, harmless, noteLines, valueRows } from './sheet-values';

installFakeDom();

type Asked = { sheets: [string, string[][]][] };
const asked: Asked[] = [];
const saved: string[] = [];
let answer: (a: Asked) => SheetValues = () => ({ cells: [], problem: null });
Object.assign(globalThis, {
  window: {
    __TAURI_INTERNALS__: {
      invoke: async (command: string, args: Asked) => {
        if (command === 'chat_save_canvas') return void saved.push((args as unknown as { content: string }).content);
        assert.equal(command, 'chat_calculate_sheet');
        asked.push(structuredClone(args));
        return answer(args);
      },
    },
  },
});

const cell = (row: number, column: number, text: string, extra: Partial<SheetCell> = {}): SheetCell => ({ sheet: 0, row, column, text, number: true, error: false, follows: false, issue: null, ...extra });
/** B4 is the sum of B2 and B3, as the backend would answer. */
const sum = (a: Asked): SheetValues => ({ cells: [cell(3, 1, String(Number(a.sheets[0]![1][1]![1]) + Number(a.sheets[0]![1][2]![1])))], problem: null });
const settle = () => new Promise((done) => setTimeout(done, 5));
const card = (content: string, extra: Partial<Extract<Part, { kind: 'tool' }>> = {}, live = false) =>
  renderSheetCard({ kind: 'tool', callId: 'c1', name: 'canvas', arguments: { kind: 'sheet', content }, output: '{"id":"s1"}', isError: false, ...extra } as Extract<Part, { kind: 'tool' }>, live);
const td = (root: unknown, row: number, column: number): FakeElement => byTag(byTag(root, 'tr')[row + 1]!, 'td')[column]!;
const press = (el: FakeElement, key: string) => {
  let stopped = false;
  const event = { key, preventDefault() {}, stopPropagation: () => (stopped = true) };
  for (const fn of el.listeners.get('keydown') ?? []) (fn as unknown as (e: unknown) => void)(event);
  return stopped;
};
const type = (el: FakeElement, text: string) => {
  el.textContent = text;
  el.fire('input');
};

test('the grid shows values, and the formula of the cell being edited', async () => {
  answer = sum;
  const root = card('Item,Cost\nRent,1200\nFood,350\nTotal,=SUM(B2:B3)');
  await settle();
  const total = td(root, 3, 1);
  assert.equal(total.textContent, '1550');
  assert.ok(total.classList.contains('sheet-num'));
  assert.equal(total.getAttribute('aria-label'), 'B4: 1550, formula');
  total.fire('focus');
  assert.equal(total.textContent, '=SUM(B2:B3)');
  assert.match(total.getAttribute('aria-label')!, /1550, formula/);
  total.fire('blur');
  assert.equal(total.textContent, '1550');
  assert.equal(td(root, 1, 1).getAttribute('aria-label'), null);
});

test('amounts are aligned like the results that come from them', () => {
  const root = card('Item,Cost\nRent,€1200\nTax,23%\nCode,A12');
  assert.deepEqual(
    [0, 1, 2, 3].map((r) => td(root, r, 1).classList.contains('sheet-num')),
    [false, true, true, false]
  );
});

test('a change recalculates the rest, and an unchanged cell asks nothing', async () => {
  answer = sum;
  const root = card('Item,Cost\nRent,1000\nFood,350\nTotal,=SUM(B2:B3)');
  await settle();
  const before = asked.length;
  const rent = td(root, 1, 1);
  rent.fire('focus');
  rent.fire('blur');
  assert.equal(asked.length, before);
  rent.fire('focus');
  type(rent, '2000');
  rent.fire('blur');
  await settle();
  assert.equal(asked.length, before + 1);
  assert.equal(td(root, 3, 1).textContent, '2350');
});

test('a slow answer does not replace a newer one', async () => {
  const waiting: (() => void)[] = [];
  const invoke = (globalThis as unknown as { window: { __TAURI_INTERNALS__: { invoke: unknown } } }).window.__TAURI_INTERNALS__;
  const usual = invoke.invoke;
  invoke.invoke = (_: string, args: Asked) => {
    const values = sum(structuredClone(args));
    return new Promise((done) => waiting.push(() => done(values)));
  };
  const root = card('Item,Cost\nRent,1\nFood,1\nTotal,=SUM(B2:B3)');
  const rent = td(root, 1, 1);
  rent.fire('focus');
  type(rent, '5');
  rent.fire('blur');
  waiting[1]!();
  await settle();
  waiting[0]!();
  await settle();
  invoke.invoke = usual;
  assert.equal(td(root, 3, 1).textContent, '6');
});

test('Escape puts back what the cell had, and only then keeps the key to itself', async () => {
  answer = sum;
  const root = card('Item,Cost\nRent,7\nFood,3\nTotal,=SUM(B2:B3)');
  await settle();
  const total = td(root, 3, 1);
  total.fire('focus');
  assert.equal(press(total, 'Escape'), false);
  type(total, '=1');
  assert.equal(press(total, 'Escape'), true);
  assert.equal(total.textContent, '=SUM(B2:B3)');
  total.fire('blur');
  assert.equal(total.textContent, '10');
  const save = byTag(root, 'button').find((b) => b.textContent === 'Save')!;
  assert.equal((save as unknown as { disabled: boolean }).disabled, true);
});

test('spaces that the editor makes unbreakable do not break a formula', async () => {
  answer = () => ({ cells: [], problem: null });
  const root = card('a,b\n1,2');
  const a = td(root, 1, 0);
  a.fire('focus');
  type(a, '=SUM(B2,\u00a0B2)');
  a.fire('blur');
  await settle();
  assert.equal(asked[asked.length - 1]!.sheets[0]![1][1]![0], '=SUM(B2, B2)');
});

test('an error is said in words under the grid and in the cell’s name', async () => {
  answer = () => ({ cells: [cell(1, 0, '#NAME?', { number: false, error: true, issue: { kind: 'function', name: 'SOMA' } }), cell(1, 1, '#NAME?', { number: false, error: true, follows: true })], problem: null });
  const root = card('a,b\n=SOMA(B1),=A2');
  await settle();
  const note = byClass(root, 'sheet-note')[0]!;
  assert.equal(note.getAttribute('role'), 'status');
  assert.equal(note.textContent, 'A2 #NAME? Cortex does not calculate SOMA. Function names are in English, like SUM.');
  assert.match(td(root, 1, 0).getAttribute('aria-label')!, /A2: #NAME\?, formula\. Cortex does not calculate SOMA/);
  assert.match(td(root, 1, 1).getAttribute('aria-label')!, /A cell it uses gives an error/);
  assert.ok(td(root, 1, 0).classList.contains('sheet-error'));
});

test('a sheet that is not calculated shows its formulas and says why', async () => {
  answer = () => ({ cells: [], problem: 'tooLarge' });
  const root = card('a\n=1+2');
  await settle();
  assert.equal(td(root, 1, 0).textContent, '=1+2');
  assert.match(byClass(root, 'sheet-note')[0]!.textContent, /too large to calculate/);
});

test('nothing is calculated while a sheet is written, or without formulas', async () => {
  const before = asked.length;
  card('a,b\n1,=A2+41', { output: null }, true);
  card('a,b\n1,2');
  await settle();
  assert.equal(asked.length, before);
});

test('every error has a sentence, and a long list is counted', () => {
  const kinds = ['function', 'arguments', 'name', 'sheet'].map((kind) => ({ kind, name: 'X' })).concat(['unclosed', 'separator', 'several', 'tooLong', 'unreadable'].map((kind) => ({ kind, name: 'X' })));
  const said = kinds.map((issue) => errorReason(cell(0, 0, '#ERROR!', { error: true, issue: issue as SheetCell['issue'] })));
  const codes = ['#DIV/0!', '#VALUE!', '#REF!', '#N/A', '#NUM!', '#CIRC!', '#NULL!'].map((text) => errorReason(cell(0, 0, text, { error: true })));
  assert.equal(new Set([...said, ...codes]).size, kinds.length + codes.length);
  const many = Array.from({ length: 5 }, (_, i) => cell(i, 0, '#N/A', { sheet: 1, error: true }));
  const lines = noteLines({ cells: many, problem: null }, [
    { name: 'A', rows: [] },
    { name: 'Costs', rows: [] },
  ]);
  assert.match(lines[0]!.textContent!, /^Costs!A1 #N\/A /);
  assert.equal(lines[3]!.textContent, 'And 2 more cells with errors.');
});

test('what leaves for another spreadsheet are values that run nothing', () => {
  const sheets = [{ name: 'S', rows: [['-5', '=1+1', '=cmd', '@x', '+3 €', '-2+3', '-', '−4']] }];
  const values = { cells: [cell(0, 1, '2'), cell(0, 2, '#NAME?')], problem: null };
  assert.deepEqual(harmless(valueRows(sheets, 0, values)), [['-5', '2', '#NAME?', "'@x", '+3 €', "'-2+3", '-', '−4']]);
  assert.deepEqual(harmless([['=x']]), [["'=x"]]);
});

test('rows and columns keep the places that formulas name', () => {
  assert.deepEqual([0, 25, 26, 701, 702].map(columnName), ['A', 'Z', 'AA', 'ZZ', 'AAA']);
  const rows = [[''], ['=A1']];
  assert.deepEqual(splitSheets(toCsv(rows))[0]!.rows, rows);
  assert.deepEqual(splitSheets('```csv\na,b\n```')[0]!.rows, [['a', 'b']]);
});

test('a sheet alone keeps its name, which can say what is missing, when an edit is saved', async () => {
  const name = '## Sheet: Sales (first 5000 of 12000 rows)\n';
  for (const heading of [name, '']) {
    const root = card(`${heading}Item,Cost\nRent,1200`);
    const cost = td(root, 1, 1);
    cost.fire('focus');
    type(cost, '1300');
    cost.fire('blur');
    byTag(root, 'button')
      .find((b) => b.textContent.trim() === 'Save')!
      .fire('click');
    await settle();
    assert.equal(saved.pop(), `${heading}Item,Cost\nRent,1300`);
  }
});
