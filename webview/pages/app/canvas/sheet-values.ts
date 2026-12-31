/**
 * The calculated values of a sheet (change `sheet-formulas`): asked of the backend, which
 * calculates in a process of its own, and said in words where a formula gives an error. The grid
 * (`sheet.ts`) and the views that only show a sheet use the same ones.
 */
import { invoke } from '../core/call';
import type { SheetCell, SheetValues } from '../core/generated/ipc';
import { sentence } from '../core/i18n';
import { plural } from '../core/plural';
import { clear, h } from '../ui/h';

export interface Sheet {
  name: string;
  rows: string[][];
}

const NOTHING: SheetValues = { cells: [], problem: null };
/** How long an answer is used again: a card is redrawn often, and TODAY() changes. */
const FRESH_MS = 60_000;
/** Errors listed under a sheet at most; the rest are counted. */
const LISTED = 3;

const answers = new Map<string, { at: number; values: Promise<SheetValues> }>();

/** Whether a cell holds a formula. */
export function isFormula(cell: string): boolean {
  return /^\s*=\s*\S/.test(cell);
}

/** The value of every formula of `sheets`. Without formulas nothing is asked. */
export function calculateSheets(sheets: readonly Sheet[]): Promise<SheetValues> {
  if (!sheets.some((s) => s.rows.some((r) => r.some(isFormula)))) return Promise.resolve(NOTHING);
  const asked = sheets.map((s) => [s.name, s.rows] as const);
  const key = JSON.stringify(asked);
  const known = answers.get(key);
  if (known && Date.now() - known.at < FRESH_MS) return known.values;
  const values = invoke<SheetValues>('chat_calculate_sheet', { sheets: asked }).catch((): SheetValues => ({ cells: [], problem: 'failed' }));
  answers.set(key, { at: Date.now(), values });
  if (answers.size > 8) answers.delete(answers.keys().next().value!);
  return values;
}

/** A column's letters: A, Z, AA. */
export function columnName(column: number): string {
  let name = '';
  for (let n = column + 1; n > 0; n = Math.floor((n - 1) / 26)) name = String.fromCharCode(65 + ((n - 1) % 26)) + name;
  return name;
}

export function cellName(cell: Pick<SheetCell, 'row' | 'column'>): string {
  return `${columnName(cell.column)}${cell.row + 1}`;
}

const words = (template: string, ...values: string[]) => sentence(template, ...values).join('');

/** Why a formula gives an error, in the interface's language. */
export function errorReason(cell: SheetCell): string {
  const { issue } = cell;
  switch (issue?.kind) {
    case 'function':
      return words('Cortex does not calculate {0}. Function names are in English, like SUM.', issue.name);
    case 'arguments':
      return words('{0} does not work with these values.', issue.name);
    case 'name':
      return words('{0} is not a cell. Put texts in quotes.', issue.name);
    case 'sheet':
      return words('There is no sheet called {0} here.', issue.name);
    case 'unclosed':
      return words('A parenthesis is not closed.');
    case 'separator':
      return words('Put a comma between values, not a semicolon.');
    case 'several':
      return words('This formula gives several values, and a cell holds one.');
    case 'tooLong':
      return words('This formula is too long.');
    case 'unreadable':
      return words('This is not a formula that Cortex can read.');
  }
  if (cell.follows) return words('A cell it uses gives an error.');
  switch (cell.text) {
    case '#DIV/0!':
      return words('It divides by zero or by an empty cell.');
    case '#VALUE!':
      return words('It needs a number and found a text.');
    case '#REF!':
      return words('It names a cell that is not there.');
    case '#N/A':
      return words('What it looks for was not found.');
    case '#NUM!':
      return words('Its result is not a possible number.');
    case '#CIRC!':
      return words('It depends on its own result.');
    default:
      return words('This formula gives an error.');
  }
}

/** Why nothing was calculated. The exports say the same sentences (`sheets/process.rs`). */
export function problemText(problem: NonNullable<SheetValues['problem']>): string {
  switch (problem) {
    case 'tooLarge':
      return words('This sheet is too large to calculate: at most 200,000 cells and 20,000 formulas.');
    case 'tooSlow':
      return words('This sheet took too long to calculate.');
    case 'failed':
      return words('This sheet could not be calculated. One of its formulas may use an extreme value.');
  }
}

/** What a screen reader says of a formula's cell: where it is, its value, and that it is a formula. */
export function formulaLabel(cell: SheetCell): string {
  const label = words('{0}: {1}, formula', cellName(cell), cell.text);
  return cell.error ? `${label}. ${errorReason(cell)}` : label;
}

/** The lines under a sheet: why it was not calculated, or its first cells with an error. */
export function noteLines(values: SheetValues, sheets: readonly Sheet[]): HTMLElement[] {
  if (values.problem) return [h('div', {}, problemText(values.problem))];
  const wrong = values.cells.filter((c) => c.error && !c.follows);
  const lines = wrong.slice(0, LISTED).map((c) => {
    const place = sheets.length > 1 ? `${sheets[c.sheet]?.name ?? ''}!${cellName(c)}` : cellName(c);
    return h('div', {}, h('bdi', { class: 'no-translate' }, `${place} ${c.text}`), ' ', h('span', { class: 'no-translate' }, errorReason(c)));
  });
  const more = wrong.length - lines.length;
  if (more > 0) lines.push(h('div', {}, plural(more, { one: 'And {0} more cell with an error.', other: 'And {0} more cells with errors.' })));
  return lines;
}

/** The rows of sheet `index` with each formula's value. */
export function valueRows(sheets: readonly Sheet[], index: number, values: SheetValues): string[][] {
  const rows = (sheets[index]?.rows ?? []).map((r) => [...r]);
  for (const c of values.cells) if (c.sheet === index && rows[c.row]) rows[c.row]![c.column] = c.text;
  return rows;
}

const NUMBER = /^[+\-−]?\s*[€$£¥₹₩]?[\d\s.,]*\d(e[+-]?\d+)?\s*[%€$£¥₹₩]?$/i;

/** Whether a cell that is not a formula shows a number, an amount or a percentage. */
export function isNumber(cell: string): boolean {
  return NUMBER.test(cell.trim());
}

/** `rows` for another spreadsheet: a text it would take for a formula gets a `'` in front. */
export function harmless(rows: readonly (readonly string[])[]): string[][] {
  return rows.map((r) => r.map((cell) => (/^\s*[=+\-@]\s*\S/.test(cell) && !isNumber(cell) ? `'${cell}` : cell)));
}

/**
 * Puts the values in a sheet that is only shown: `cells[sheet][row][column]` are its elements. A
 * formula is in its cell's tooltip. The result is the line for under the sheet, empty until then.
 */
export function showValues(sheets: readonly Sheet[], cells: readonly HTMLElement[][][]): HTMLElement {
  const note = h('div', { class: 'sheet-note', role: 'status' });
  void calculateSheets(sheets).then((values) => {
    for (const c of values.cells) {
      const el = cells[c.sheet]?.[c.row]?.[c.column];
      if (!el) continue;
      el.setAttribute('title', el.textContent ?? '');
      el.textContent = c.text;
      el.classList.toggle('sheet-num', c.number);
      el.classList.toggle('sheet-error', c.error);
    }
    clear(note, noteLines(values, sheets));
  });
  return note;
}
