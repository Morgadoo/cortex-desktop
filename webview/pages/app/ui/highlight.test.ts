/** Syntax colour must preserve the code actions, text and diff prefix. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { installFakeDom } from '../../../testing/fake-dom';
import { h } from './h';
import { paintCode } from './highlight';

installFakeDom();
test('only code children change and markup remains literal', () => {
  const copy = h('button', {}, 'Copy');
  const run = h('button', {}, 'Run');
  const source = '+🌍 let x = "<script>";\n';
  const code = h('code', {}, source);
  const block = h('div', {}, copy, run, h('pre', {}, code));
  const before = block.textContent;
  paintCode(code, source, 1, {
    tokens: [
      [3, 6, 'keyword'],
      [11, 21, 'string'],
    ],
  });
  assert.equal(code.childNodes[1]?.textContent, 'let');
  assert.equal(code.textContent, source);
  assert.equal(block.textContent, before);
  assert.equal(block.childNodes[0], copy);
  assert.equal(block.childNodes[1], run);
  code.textContent = 'new';
  paintCode(code, source, 0, { tokens: [[0, 3, 'keyword']] });
  assert.equal(code.textContent, 'new');
});
