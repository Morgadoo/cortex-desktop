import assert from 'node:assert/strict';
import test from 'node:test';
import { LONG_CODE, lastLines, lineCount, openFenceCode } from './long-code';

const code = (n: number) => Array.from({ length: n }, (_, i) => `line ${i + 1}\n`).join('');

test('lines are counted as a person counts them', () => {
  assert.equal(lineCount(''), 0);
  assert.equal(lineCount('a'), 1);
  assert.equal(lineCount('a\n'), 1);
  assert.equal(lineCount('a\n\nb\n'), 3);
});

test('while it is written, a block shows its last lines and never more', () => {
  assert.equal(lastLines(code(3)), 'line 1\nline 2\nline 3');
  const shown = lastLines(code(900)).split('\n');
  assert.equal(shown.length, LONG_CODE);
  assert.equal(shown[shown.length - 1], 'line 900');
});

test('the code of an open fence is all after its first line', () => {
  assert.equal(openFenceCode('```html\n<p>\n</p>'), '<p>\n</p>');
  assert.equal(openFenceCode('```ht'), '');
});
