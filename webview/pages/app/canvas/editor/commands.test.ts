import assert from 'node:assert/strict';
import test from 'node:test';
import { Editor } from '@tiptap/core';
import { COMMAND_IDS, COMMANDS, type CommandId, command, toolbarState } from './commands';
import { documentExtensions, fromMarkdown, toMarkdown } from './markdown';
import { safeHref, toFrame } from './protocol';

/** A headless editor (no window: Tiptap 3 runs on JSON content with no element) holding `markdown`. */
function editorWith(markdown: string): Editor {
  return new Editor({ element: null, extensions: documentExtensions(), content: fromMarkdown(markdown), injectCSS: false });
}

/** Selects the text `word` (its first occurrence) in the editor. */
function select(editor: Editor, word: string) {
  let at = -1;
  editor.state.doc.descendants((node, pos) => {
    if (at < 0 && node.isText && node.text?.includes(word)) at = pos + node.text.indexOf(word);
  });
  assert.ok(at >= 0, `no ${word}`);
  editor.commands.setTextSelection({ from: at, to: at + word.length });
}

function run(markdown: string, word: string, id: CommandId, href?: string): { editor: Editor; out: string } {
  const editor = editorWith(markdown);
  select(editor, word);
  assert.ok(command(id).run(editor, href), `${id} did not run`);
  return { editor, out: toMarkdown(editor.getJSON()) };
}

test('every command id has one entry in the table', () => {
  assert.deepEqual(
    COMMANDS.map((c) => c.id),
    [...COMMAND_IDS]
  );
});

test('inline marks give their Markdown and read back as active', () => {
  const cases: [CommandId, string][] = [
    ['bold', 'Say **hello** there\n'],
    ['italic', 'Say *hello* there\n'],
    ['strike', 'Say ~~hello~~ there\n'],
    ['code', 'Say `hello` there\n'],
  ];
  for (const [id, expected] of cases) {
    const { editor, out } = run('Say hello there\n', 'hello', id);
    assert.equal(out, expected, id);
    assert.ok(toolbarState(editor).active.includes(id), `${id} not active`);
    // Running it again takes it off.
    command(id).run(editor);
    assert.equal(toMarkdown(editor.getJSON()), 'Say hello there\n', `${id} off`);
  }
});

test('block commands give their Markdown', () => {
  const cases: [CommandId, string][] = [
    ['h1', '# Plan\n'],
    ['h2', '## Plan\n'],
    ['h3', '### Plan\n'],
    ['bullet', '- Plan\n'],
    ['number', '1. Plan\n'],
    ['task', '- [ ] Plan\n'],
    ['quote', '> Plan\n'],
    ['codeblock', '```\nPlan\n```\n'],
  ];
  for (const [id, expected] of cases) {
    const { editor, out } = run('Plan\n', 'Plan', id);
    assert.equal(out, expected, id);
    assert.ok(toolbarState(editor).active.includes(id), `${id} not active`);
  }
});

test('a link is set on the selection, changed and removed', () => {
  const { editor, out } = run('See the site\n', 'site', 'link', 'https://example.com');
  assert.equal(out, 'See the [site](https://example.com)\n');
  const state = toolbarState(editor);
  assert.ok(state.active.includes('link'));
  assert.equal(state.link, 'https://example.com');
  command('link').run(editor, '');
  assert.equal(toMarkdown(editor.getJSON()), 'See the site\n');
});

test('a table is inserted with a header row and grows', () => {
  const editor = editorWith('Data\n');
  editor.commands.setTextSelection(5);
  assert.ok(command('table').run(editor));
  assert.ok(toolbarState(editor).inTable);
  assert.ok(toolbarState(editor).disabled.includes('table'));
  command('add-column').run(editor);
  const out = toMarkdown(editor.getJSON());
  const rows = out.split('\n').filter((l) => l.startsWith('|'));
  // A header, its separator and two body rows, three columns each.
  assert.equal(rows.length, 4, out);
  for (const row of rows) assert.equal(row.split('|').length - 2, 3, row);
  command('delete-table').run(editor);
  assert.equal(toMarkdown(editor.getJSON()), 'Data\n');
});

test('a horizontal line', () => {
  // Undo and redo are ProseMirror's history, which needs a mounted view: they are tried in the app.
  const editor = editorWith('Top\n');
  editor.commands.setTextSelection(4);
  command('rule').run(editor);
  assert.match(toMarkdown(editor.getJSON()), /^Top\n\n---/);
});

test('only safe link addresses reach the frame', () => {
  assert.equal(safeHref('example.com'), 'https://example.com');
  assert.equal(safeHref('ana@example.com'), 'mailto:ana@example.com');
  assert.equal(safeHref('http://x.org/a?b'), 'http://x.org/a?b');
  assert.equal(safeHref('javascript:alert(1)'), null);
  assert.equal(safeHref('data:text/html,x'), null);
  assert.deepEqual(toFrame({ editorKey: 'k', type: 'command', id: 'link', href: 'javascript:x' }, 'k'), null);
  assert.deepEqual(toFrame({ editorKey: 'k', type: 'command', id: 'link', href: '' }, 'k'), { type: 'command', id: 'link', href: '' });
  assert.equal(toFrame({ editorKey: 'other', type: 'focus' }, 'k'), null);
  assert.equal(toFrame({ editorKey: 'k', type: 'command', id: 'eval' }, 'k'), null);
  // Colours only: anything that could load something is dropped.
  const load = toFrame({ editorKey: 'k', type: 'load', markdown: '# x', theme: { '--text': '#123', '--bg': 'url(http://x)', color: 'red' } }, 'k');
  assert.deepEqual(load, { type: 'load', markdown: '# x', theme: { '--text': '#123' }, dark: false, dir: 'ltr' });
});
