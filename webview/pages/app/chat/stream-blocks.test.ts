import assert from 'node:assert/strict';
import test from 'node:test';
import type { Part } from '../core/api';
import { chunks, perfCorpus } from '../core/perf-corpus';
import { markdownSource } from '../ui/markdown-source';
import { diffBlocks, extendBlocks, isOpenFence, partKey, splitBlocks } from './stream-blocks';

/** An answer with every kind of block the renderer treats differently, and the joins between them. */
const MIXED = [
  '# Title\n\nA paragraph with **bold**, `code $$ here` and $x^2$ inline.\nIt goes on a second line.\n\n',
  'Setext heading\n===\n\n',
  '- one\n- two\n  - nested\n\n- three after a blank line\n\n  continued in item three\n\n',
  '1. first\n2. second\n\n',
  '> a quote\n>\n> with two paragraphs\n\n',
  '| a | b |\n|---|---:|\n| 1 | `x|y` |\n| 2 | 3 |\n\n',
  '```python\ndef f():\n\n    return "$$ not math"\n```\n\n',
  '~~~\ntilde fence\n~~~\nA paragraph right after a fence.\n\n',
  '    indented code\n\n    more indented code\n\n',
  '$$\na = b\n\nc = d\n$$\n\n',
  '\\[\nx\n\ny\n\\]\n\n',
  ':::writing\nA draft\n\nwith a blank line\n:::\n\n',
  '---\n\n',
  'A [link](https://example.org) and ![an image](data:image/png;base64,AAAA).\n\n',
  'Last paragraph, $5 and $10, not math.',
].join('');

/** What a conversion shows, with each block's own numbering of formulas and drafts replaced by their content. */
function shown(source: string): string {
  const { html, math, writing } = markdownSource(source);
  return html
    .replace(/@@MATH(\d+)@@/g, (_, n: string) => {
      const f = math.formulas[Number(n)]!;
      return `<math ${f.display ? 'block' : 'inline'}>${f.tex}</math>`;
    })
    .replace(/<div data-writing="(\d+)"><\/div>/g, (_, n: string) => `<writing>${writing.blocks[Number(n)]}</writing>`);
}

/** Streams `text` in pieces of `size`, as the live turn does, and checks every frame against a whole conversion. */
function streamMatchesWhole(text: string, size: number, everyFrame: boolean) {
  let blocks: string[] = [];
  let so = '';
  for (const piece of chunks(text, size)) {
    const next = so + piece;
    blocks = extendBlocks(blocks, so, next);
    so = next;
    assert.equal(blocks.join(''), so, 'the blocks are the text');
    if (everyFrame || so === text) {
      assert.deepEqual(blocks, splitBlocks(so), `cutting from the last block equals cutting it all, at ${so.length}`);
      assert.equal(blocks.map(shown).join(''), shown(so), `block by block equals whole, at ${so.length}`);
    }
  }
}

test('splits paragraphs, headings, lists, tables and code into blocks', () => {
  const blocks = splitBlocks('# H\n\npara\n\n- a\n- b\n\n| a |\n|---|\n| 1 |\n\n```\ncode\n```\n');
  assert.deepEqual(blocks, ['# H\n\n', 'para\n\n', '- a\n- b\n\n', '| a |\n|---|\n| 1 |\n\n', '```\ncode\n```\n']);
});

test('an unclosed code fence is one block to the end', () => {
  const blocks = splitBlocks('Intro\n\n```ts\nconst a = 1;\n\n# not a heading\n\nmore');
  assert.deepEqual(blocks, ['Intro\n\n', '```ts\nconst a = 1;\n\n# not a heading\n\nmore']);
});

test('math between $$ across a blank line stays one block', () => {
  assert.deepEqual(splitBlocks('Before\n\n$$\na\n\nb\n$$\n\nAfter'), ['Before\n\n', '$$\na\n\nb\n$$\n\n', 'After']);
  // `$$` in code is not math, so it opens nothing.
  assert.deepEqual(splitBlocks('```\n$$\n```\n\nNext\n\nLast'), ['```\n$$\n```\n\n', 'Next\n\n', 'Last']);
  // A writing block with a blank line is one block too.
  assert.deepEqual(splitBlocks(':::writing\na\n\nb\n:::\n\nAfter'), [':::writing\na\n\nb\n:::\n\n', 'After']);
});

test('appending text changes only the last block', () => {
  const before = splitBlocks('# H\n\nOne\n\nTwo');
  const after = extendBlocks(before, '# H\n\nOne\n\nTwo', '# H\n\nOne\n\nTwo three');
  assert.deepEqual(diffBlocks(before, after), { keep: 2 });
  assert.equal(after.length, 3);
});

test('a list item after a blank line changes the list block, not the ones before', () => {
  const text = 'Intro\n\n- a\n- b\n\n';
  const before = splitBlocks(text);
  const after = extendBlocks(before, text, `${text}- c`);
  assert.deepEqual(after, ['Intro\n\n', '- a\n- b\n\n- c']);
  assert.deepEqual(diffBlocks(before, after), { keep: 1 });
  assert.equal(after.map(shown).join(''), shown(`${text}- c`), 'the loose list is drawn as a whole one is');
});

test('diffBlocks keeps the common prefix', () => {
  assert.deepEqual(diffBlocks(['a', 'b', 'c'], ['a', 'b', 'x', 'y']), { keep: 2 });
  assert.deepEqual(diffBlocks([], ['a']), { keep: 0 });
  assert.deepEqual(diffBlocks(['a'], ['a']), { keep: 1 });
});

test('streamed block by block, the answer converts as it does whole, at every frame', () => {
  for (const size of [1, 7, 20]) streamMatchesWhole(MIXED, size, true);
});

test('the measurement corpus streamed block by block converts as it does whole', () => {
  streamMatchesWhole(perfCorpus(6000), 20, true);
  streamMatchesWhole(perfCorpus(20_000), 20, false);
});

test('a growing tool argument changes the key', () => {
  const tool = (args: Record<string, unknown>, output: string | null = null): Part => ({ kind: 'tool', callId: 'c', name: 'fs_write', arguments: args, output, isError: false });
  assert.notEqual(partKey(tool({ content: 'ab' }), ''), partKey(tool({ content: 'abc' }), ''));
  assert.notEqual(partKey(tool({}), ''), partKey(tool({}, 'done'), ''), 'a result arriving');
  assert.notEqual(partKey(tool({}), '2s'), partKey(tool({}), '3s'), 'the shown duration');
  assert.notEqual(partKey(tool({}), '', 'a'), partKey(tool({}), '', 'b'), 'sub-agent progress');
  assert.equal(partKey(tool({ content: 'ab' }), '1s'), partKey(tool({ content: 'ab' }), '1s'));
  assert.notEqual(partKey({ kind: 'reasoning', text: 'a' }, ''), partKey({ kind: 'reasoning', text: 'ab' }, ''));
});

test('streamed snippets wait for a matching closing fence', () => {
  assert.ok(isOpenFence('````ts\nconst x = 1;\n```'));
  assert.ok(isOpenFence('~~~sh\necho hello\n```'));
  assert.equal(isOpenFence('~~~sh\necho hello\n~~~~\n'), false);
  assert.equal(isOpenFence('```py\nf()\n```'), false);
});
