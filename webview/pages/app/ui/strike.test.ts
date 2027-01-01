import assert from 'node:assert/strict';
import test from 'node:test';
import { fromMarkdown, toMarkdown } from '../canvas/editor/markdown';
import { markdownSource } from './markdown-source';

const AMOUNTS = 'In winter ~4.000 € and ~8.000 € in summer, or a~b~c.';

test('one tilde stands for itself and two strike the text through', () => {
  assert.equal(markdownSource(AMOUNTS).html.trim(), `<p>${AMOUNTS}</p>`);
  assert.match(markdownSource('Now ~~40 €~~ 30 €').html, /<del>40 €<\/del>/);
});

test('the document editor reads it the same way, also after writing it', () => {
  const read = fromMarkdown(AMOUNTS);
  assert.deepEqual(read.content, [{ type: 'paragraph', content: [{ type: 'text', text: AMOUNTS }] }]);
  assert.deepEqual(fromMarkdown(toMarkdown(read)), read);
  assert.ok(JSON.stringify(fromMarkdown('Now ~~40 €~~ 30 €')).includes('strike'));
});
