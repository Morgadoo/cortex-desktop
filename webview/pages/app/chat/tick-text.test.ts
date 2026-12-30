import assert from 'node:assert/strict';
import test from 'node:test';
import { markdownSource } from '../ui/markdown-source';
import { boxes, ticked } from './tick-text';

const LIST = 'A lista:\n\n- [ ] Leite\n- [x] Pão\n  1. [ ] Ovos\n\n```\n- [ ] código\n```\n\n> * [X] Maçãs\n\n- [link](a)\n- []\n';

test('one box is ticked or cleared, and the rest of the text stays', () => {
  assert.equal(boxes(LIST).length, 4);
  assert.equal(ticked(LIST, 0, true), LIST.replace('[ ] Leite', '[x] Leite'));
  assert.equal(ticked(LIST, 1, false), LIST.replace('[x] Pão', '[ ] Pão'));
  assert.equal(ticked(LIST, 3, false), LIST.replace('[X] Maçãs', '[ ] Maçãs'));
  assert.equal(ticked(LIST, 9, true), LIST);
});

test('the boxes found in the text are those drawn', () => {
  for (const text of [LIST, '- [ ] a\n\n- [ ] b\n', 'nada', '~~~\n- [ ] a\n~~~\n- [x] b']) assert.equal(markdownSource(text).html.split('data-task=').length - 1, boxes(text).length, text);
});

test('no input comes out of Markdown', () => {
  assert.equal(markdownSource('- [ ] a').html.includes('<input'), false);
});
