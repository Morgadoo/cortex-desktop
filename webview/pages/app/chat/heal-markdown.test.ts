import assert from 'node:assert/strict';
import test from 'node:test';
import { marked } from 'marked';
import { healMarkdown } from './heal-markdown';

/** What the renderer makes of the healed block, without the paragraph around it. */
const html = (block: string) => (marked.parse(healMarkdown(block), { async: false }) as string).trim().replace(/^<p>|<\/p>$/g, '');

test('open emphasis is closed', () => {
  assert.equal(html('This is **impor'), 'This is <strong>impor</strong>');
  assert.equal(html('an *ital'), 'an <em>ital</em>');
  assert.equal(html('a __strong'), 'a <strong>strong</strong>');
  assert.equal(html('gone ~~wro'), 'gone <del>wro</del>');
  assert.equal(html('**bold and *both'), '<strong>bold and <em>both</em></strong>');
  assert.equal(html('***both'), '<em><strong>both</strong></em>');
});

test('a link being written shows its text; an image nothing yet', () => {
  assert.equal(html('See [the docs](https://exa'), 'See the docs');
  assert.equal(html('[a](ht'), 'a');
  assert.equal(html('See [the do'), 'See the do');
  assert.equal(html('Look: ![a chart](https://ex').trim(), 'Look:');
  assert.equal(html('Look: ![a ch').trim(), 'Look:');
});

test('open inline code is closed, and emphasis around it after it', () => {
  assert.equal(html('run `npm te'), 'run <code>npm te</code>');
  assert.equal(html('**use `x'), '<strong>use <code>x</code></strong>');
  // Inside code, nothing is emphasis.
  assert.equal(html('call `f(*args'), 'call <code>f(*args</code>');
});

test('an opener with nothing after it yet is dropped, not doubled', () => {
  assert.equal(healMarkdown('Hello **'), 'Hello ');
  assert.equal(healMarkdown('Hello `'), 'Hello ');
  assert.equal(healMarkdown('Hello **world **'), 'Hello **world**');
  assert.equal(healMarkdown('ends with x**'), 'ends with x');
});

test('what is not emphasis is left alone', () => {
  for (const plain of ['snake_case and a_b_c', '2 * 3 = 6', '- a list item', '* a star bullet', 'price $5 and $10', 'a closed **bold** and *it* and `code`', 'escaped \\*star', 'two to the 2**10 power']) {
    assert.equal(healMarkdown(plain), plain, plain);
  }
});

test('code blocks and open formulas are left as they are', () => {
  for (const block of ['```js\nconst a = **b', '~~~\nopen fence *x', '    indented *code', '$$\na = *b']) assert.equal(healMarkdown(block), block);
});

test('trailing spaces do not stop a closer from closing', () => {
  assert.equal(html('**bold words '), '<strong>bold words</strong>');
});
