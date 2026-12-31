/**
 * Sheet canvases: a table the model wrote as CSV, edited as a grid and downloaded as Excel. A cell
 * that starts with `=` is a formula: the grid shows its value, and the formula while it is edited.
 */
import type { Part } from '../core/api';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { toast } from '../ui/overlay';
import { button, iconButton } from '../ui/ui';
import { call } from '../core/call';
import type { SheetCell, SheetValues } from '../core/generated/ipc';
import { plural } from '../core/plural';
import { canvasSaved } from './canvas-state';
import { calculateSheets, columnName, formulaLabel, harmless, isFormula, isNumber, noteLines, problemText, type Sheet, valueRows } from './sheet-values';

/** CSV with quoted fields, embedded commas, quotes and newlines. */
export function parseCsv(text: string): string[][] {
  const rows: string[][] = [];
  let row: string[] = [];
  let field = '';
  let quoted = false;
  const src = text.replace(/^﻿/, '');
  for (let i = 0; i < src.length; i++) {
    const c = src[i]!;
    if (quoted) {
      if (c === '"' && src[i + 1] === '"') {
        field += '"';
        i++;
      } else if (c === '"') quoted = false;
      else field += c;
      continue;
    }
    if (c === '"' && field === '') quoted = true;
    else if (c === ',') {
      row.push(field);
      field = '';
    } else if (c === '\n') {
      row.push(field);
      rows.push(row);
      row = [];
      field = '';
    } else if (c !== '\r') field += c;
  }
  if (field !== '' || row.length) {
    row.push(field);
    rows.push(row);
  }
  return rows;
}

/** Tab-separated rows, as spreadsheets paste them into cells. */
export function toTsv(rows: string[][]): string {
  return rows.map((r) => r.map((c) => c.replace(/[\t\r\n]+/g, ' ')).join('\t')).join('\n');
}

export function toCsv(rows: string[][]): string {
  const lines = rows.map((r) => r.map((v) => (/[",\n\r]/.test(v) ? `"${v.replace(/"/g, '""')}"` : v)).join(','));
  // An empty first line would be trimmed when the sheet is read, and the rows would move up.
  if (lines[0] !== undefined && !lines[0].trim()) lines[0] = '""';
  return lines.join('\n');
}

function unfence(content: string): string {
  const t = content.trim();
  const m = t.match(/^```(?:csv)?\s*\n([\s\S]*?)\n?```$/);
  return m ? m[1]!.trim() : t;
}

function idOf(part: Extract<Part, { kind: 'tool' }>): string | null {
  if (typeof part.arguments.id === 'string' && part.arguments.id) return part.arguments.id;
  try {
    return part.output ? ((JSON.parse(part.output) as { id?: string }).id ?? null) : null;
  } catch {
    return null;
  }
}

/** A sheet the model created or edited: an editable grid with save, copy and download. */
export function renderSheetCard(part: Extract<Part, { kind: 'tool' }>, live: boolean, open?: (id: string) => void): HTMLElement {
  const title = canvasSaved(part).title ?? 'Sheet';
  // Several sheets, as tabs at the bottom (Vibe); content without `## Sheet:` lines is one.
  const sheets = splitSheets(typeof part.arguments.content === 'string' ? part.arguments.content : '');
  let current = 0;
  let rows = sheets[0]!.rows;
  const tabs = h('div', { class: 'sheet-tabs' });
  const width = () => Math.max(1, ...rows.map((r) => r.length));
  const grid = h('div', { class: 'sheet-grid' });
  let dirty = false;
  const save = button({ variant: 'primary', size: 'sm', label: 'Save', disabled: true });
  const markDirty = () => {
    dirty = true;
    save.disabled = false;
  };
  const writing = live && part.output === null;
  const note = h('div', { class: 'sheet-note', role: 'status' });
  /** The current sheet's cells, as drawn. */
  let cells: HTMLElement[][] = [];
  let values: SheetValues = { cells: [], problem: null };
  let results = new Map<string, SheetCell>();
  /** The cell being edited, with what it had. */
  let editing: { r: number; c: number; had: string; dirty: boolean } | null = null;
  let asked = 0;
  const all = (): Sheet[] => {
    sheets[current]!.rows = rows;
    return sheets;
  };
  /** Draws a cell as its value, or as it is written while it is edited. */
  const paint = (r: number, c: number) => {
    const td = cells[r]?.[c];
    if (!td) return;
    const raw = rows[r]?.[c] ?? '';
    const result = isFormula(raw) ? results.get(`${current}:${r}:${c}`) : undefined;
    if (editing?.r !== r || editing.c !== c) td.textContent = result?.text ?? raw;
    td.classList.toggle('sheet-num', result ? result.number : r > 0 && isNumber(raw));
    td.classList.toggle('sheet-error', !!result?.error);
    // Editable cells are the person's text, which the page does not translate: this is, already.
    if (result) td.setAttribute('aria-label', formulaLabel(result));
    else td.removeAttribute('aria-label');
  };
  const paintAll = () => cells.forEach((row, r) => row.forEach((_, c) => paint(r, c)));
  /** Asks for the values as the sheet is now; the old ones stay until they come. */
  const recalculate = async (): Promise<SheetValues> => {
    const turn = ++asked;
    const now = await calculateSheets(all());
    if (turn !== asked) return now;
    values = now;
    results = new Map(values.cells.map((v) => [`${v.sheet}:${v.row}:${v.column}`, v]));
    paintAll();
    clear(note, noteLines(values, sheets));
    return now;
  };
  const render = () => {
    editing = null;
    cells = [];
    const cols = width();
    const table = h('table', { class: 'sheet' });
    const colLetters = h(
      'tr',
      {},
      h('th', { class: 'corner' }),
      Array.from({ length: cols }, (_, c) => h('th', { class: 'col-head' }, columnName(c)))
    );
    table.append(h('thead', {}, colLetters));
    const body = h('tbody');
    rows.forEach((row, r) => {
      const tr = h('tr', { class: r === 0 ? 'header-row' : '' }, h('th', { class: 'row-head' }, String(r + 1)));
      cells[r] = [];
      for (let c = 0; c < cols; c++) {
        const td = h('td', { contenteditable: 'true', spellcheck: 'false' }, row[c] ?? '');
        cells[r]!.push(td);
        paint(r, c);
        const write = (text: string) => {
          while (rows[r]!.length <= c) rows[r]!.push('');
          rows[r]![c] = text;
        };
        // Where a formula takes the place of its value, the caret goes to its end.
        let swapped = false;
        const toEnd = () => {
          const caret = window.getSelection?.();
          caret?.selectAllChildren(td);
          caret?.collapseToEnd();
        };
        td.addEventListener('focus', () => {
          const raw = rows[r]?.[c] ?? '';
          editing = { r, c, had: raw, dirty };
          if (td.textContent === raw) return;
          td.textContent = raw;
          swapped = true;
          toEnd();
        });
        // A click places the caret after the focus, by where the value was: before the `=`.
        td.addEventListener('click', () => {
          if (swapped) toEnd();
          swapped = false;
        });
        td.addEventListener('blur', () => {
          const had = editing?.had;
          swapped = false;
          editing = null;
          paint(r, c);
          if (had !== undefined && had !== (rows[r]?.[c] ?? '')) void recalculate();
        });
        td.addEventListener('input', () => {
          const text = td.textContent ?? '';
          // The editor writes a last space as an unbreakable one, which no formula has.
          write(isFormula(text) ? text.replace(/\u00a0/g, ' ') : text);
          markDirty();
        });
        td.addEventListener('keydown', (e) => {
          if (e.key === 'Escape' && editing && (rows[r]?.[c] ?? '') !== editing.had) {
            // The key undid what was typed: it does not also close what the sheet is in.
            e.preventDefault();
            e.stopPropagation();
            write(editing.had);
            td.textContent = editing.had;
            dirty = editing.dirty;
            save.disabled = !dirty;
          }
          if (e.key === 'Enter') {
            e.preventDefault();
            (td.parentElement?.nextElementSibling?.children[c + 1] as HTMLElement | undefined)?.focus();
          }
        });
        tr.append(td);
      }
      body.append(tr);
    });
    table.append(body);
    clear(grid, table);
    renderTabs();
  };
  const renderTabs = () => {
    if (sheets.length < 2 && !multi) return void clear(tabs);
    clear(
      tabs,
      sheets.map((s, i) =>
        h(
          'button',
          {
            class: `sheet-tab${i === current ? ' active' : ''}`,
            on: {
              click: () => {
                sheets[current]!.rows = rows;
                current = i;
                rows = sheets[i]!.rows;
                render();
              },
            },
          },
          s.name
        )
      ),
      h(
        'button',
        {
          class: 'sheet-tab add',
          title: 'Add a sheet',
          on: {
            click: () => {
              sheets[current]!.rows = rows;
              sheets.push({ name: `Sheet${sheets.length + 1}`, rows: [['Column 1']] });
              current = sheets.length - 1;
              rows = sheets[current]!.rows;
              markDirty();
              render();
              void recalculate();
            },
          },
        },
        icon('plus', 13)
      )
    );
  };
  const multi = sheets.length > 1;
  const contentOf = () => (all().length > 1 || sheets[0]!.name !== 'Sheet1' ? sheets.map((s) => `## Sheet: ${s.name}\n${toCsv(s.rows)}`).join('\n\n') : toCsv(rows));
  render();
  // While it is written it is not whole, and it is drawn again many times.
  if (!writing) void recalculate();
  const addRow = button({
    variant: 'subtle',
    size: 'sm',
    icon: 'plus',
    label: 'Row',
    onClick: () => {
      rows.push(Array.from({ length: width() }, () => ''));
      markDirty();
      render();
      void recalculate();
    },
  });
  const addCol = button({
    variant: 'subtle',
    size: 'sm',
    icon: 'plus',
    label: 'Column',
    onClick: () => {
      rows = rows.map((r, i) => [...r, i === 0 ? `Column ${width() + 1}` : '']);
      markDirty();
      render();
      void recalculate();
    },
  });
  /** Saves what changed; false when it could not be saved (already said). */
  const saveNow = async (): Promise<boolean> => {
    const id = idOf(part);
    if (!id || !dirty) return true;
    try {
      await call('chat_save_canvas', { id, title, content: contentOf() });
      dirty = false;
      save.disabled = true;
      toast('Saved. The assistant sees your edits on its next reply.');
      return true;
    } catch {
      return false;
    }
  };
  save.addEventListener('click', () => void saveNow());
  /** The current sheet with values, for another program; null when they are not known (said). */
  const forOthers = async (): Promise<string[][] | null> => {
    const now = await recalculate();
    if (!now.problem) return harmless(valueRows(sheets, current, now));
    toast(problemText(now.problem), 'error');
    return null;
  };
  const copy = iconButton({
    icon: 'copy',
    title: 'Copy as CSV',
    size: 'sm',
    onClick: async () => {
      const shown = await forOthers();
      if (!shown) return;
      await navigator.clipboard.writeText(toCsv(shown));
      toast('Copied as CSV.');
    },
  });
  const download = iconButton({
    icon: 'download',
    title: 'Download as Excel or CSV',
    size: 'sm',
    onClick: async () => {
      const id = idOf(part);
      if (!id) return;
      if (!(await saveNow())) return;
      const saved = await call<boolean>('chat_export_canvas', { id }).catch(() => false);
      if (saved) toast('Sheet saved.');
    },
  });
  // Google Sheets without an account link: the sheet goes on the clipboard as tab-separated
  // rows, which Sheets pastes into cells, and a new spreadsheet opens in the browser.
  const sheets_ = iconButton({
    icon: 'share',
    title: 'Open in Google Sheets',
    size: 'sm',
    onClick: async () => {
      const shown = await forOthers();
      if (!shown || !(await saveNow())) return;
      await navigator.clipboard.writeText(toTsv(shown));
      window.open('https://sheets.new', '_blank', 'noopener');
      if (values.cells.length) toast('The sheet’s values are on your clipboard: paste them (Ctrl+V) into the new Google spreadsheet. To keep the formulas, download the sheet as Excel and open that file there.');
      else toast('The sheet is on your clipboard: paste it (Ctrl+V) into the new Google spreadsheet.');
    },
  });
  const created = typeof part.arguments.id !== 'string' || !part.arguments.id;
  // The artifact panel, with the sheet's header and history (passed in: the panel shows sheets too).
  const openIt = iconButton({
    icon: 'expand',
    title: 'Open in the panel',
    size: 'sm',
    onClick: async () => {
      const id = idOf(part);
      if (id && (await saveNow())) open?.(id);
    },
  });
  return h(
    'div',
    { class: 'canvas-step' },
    h('div', { class: 'canvas-label' }, writing ? 'Building a sheet…' : created ? 'Created a sheet' : 'Edited a sheet'),
    h(
      'div',
      { class: 'canvas-card sheet-card' },
      h(
        'div',
        { class: 'canvas-head' },
        icon('apps', 16),
        h('span', { class: 'canvas-title' }, title),
        h(
          'span',
          { class: 'muted sheet-size' },
          sheets.length > 1
            ? plural(sheets.length, { one: '{0} sheet', other: '{0} sheets' })
            : [h('span', {}, plural(Math.max(0, rows.length - 1), { one: '{0} row', other: '{0} rows' })), ' × ', h('span', {}, plural(width(), { one: '{0} column', other: '{0} columns' }))]
        ),
        h('span', { class: 'spacer' }),
        addRow,
        addCol,
        save,
        copy,
        sheets_,
        download,
        open ? openIt : null
      ),
      grid,
      note,
      tabs
    )
  );
}

/** The sheets of a sheet canvas: `## Sheet: Name` starts each; without one it is a single sheet. */
export function splitSheets(text: string): Sheet[] {
  const content = unfence(text);
  if (!/^\s*## Sheet:/m.test(content)) return [{ name: 'Sheet1', rows: parseCsv(content) }];
  const out: { name: string; lines: string[] }[] = [];
  for (const line of content.split('\n')) {
    const m = line.match(/^\s*## Sheet:\s*(.*)$/);
    if (m) out.push({ name: m[1]!.trim() || `Sheet${out.length + 1}`, lines: [] });
    else out[out.length - 1]?.lines.push(line);
  }
  return out.map((s) => ({ name: s.name, rows: parseCsv(s.lines.join('\n').trim()) }));
}
