/** Source offsets, Markdown decorations and suggestions without a browser. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { CompletionContext } from '@codemirror/autocomplete';
import { EditorState } from '@codemirror/state';
import { completions, marks, sourcePatch } from './notes-editor';

test('vault marks distinguish wiki links, tags, comments, code and local embeds', () => {
  const text = '[[Alpha|A]] #ação/β `[[ignore]] #ignore` %%#hidden%% ==hi== ![[Beta]] ![alt](pic.png)\n> [!note]';
  assert.deepEqual(
    marks(text)
      .sort((a, b) => a.from - b.from)
      .map((m) => [m.kind, text.slice(m.from, m.to)]),
    [
      ['wiki', '[[Alpha|A]]'],
      ['tag', '#ação/β'],
      ['comment', '%%#hidden%%'],
      ['highlight', '==hi=='],
      ['embed', '![[Beta]]'],
      ['embed', '![alt](pic.png)'],
      ['callout', '> [!note]'],
    ]
  );
  const kinds = marks('# Title\n**bold** and *italic*').map((m) => m.kind);
  for (const kind of ['heading', 'bold', 'italic']) assert.ok(kinds.includes(kind));
});

test('vault suggestions replace only the part after the trigger', () => {
  const complete = (doc: string) => completions(new CompletionContext(EditorState.create({ doc }), doc.length, false), { id: 'one', paths: ['A/B.md'], tags: ['work'] });
  assert.deepEqual(complete('[[A'), { from: 2, options: [{ label: 'A/B', apply: 'A/B]]' }] });
  assert.deepEqual(complete('x #w'), { from: 3, options: [{ label: 'work' }] });
  assert.equal(complete('x#w'), null);
});

test('unchanged notes produce no patch and edits count original UTF-8 bytes', () => {
  const original = '\uFEFFé\r\n😀\nend';
  assert.equal(sourcePatch(original, original.replace('\r\n', '\n')), null);
  assert.deepEqual(sourcePatch(original, '\uFEFFé\n😁\nend'), { start: 7, end: 11, text: '😁' });
});
