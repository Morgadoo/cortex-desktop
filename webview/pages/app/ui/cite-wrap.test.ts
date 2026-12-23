import assert from 'node:assert/strict';
import test from 'node:test';
import { closing, opening } from './cite-wrap';

test('the marks that touch a source go with it, and nothing else does', () => {
  assert.equal(opening('Rega de manhã ('), '(');
  assert.equal(opening('segundo «\u00a0'), '«\u00a0');
  assert.equal(opening('ver ("'), '("');
  assert.equal(opening('como diz '), '');
  assert.equal(opening('(como diz '), '');
  assert.equal(closing(') e à noite.'), ')');
  assert.equal(closing(').'), ').');
  assert.equal(closing(', '), ',');
  assert.equal(closing('\u00a0»'), '\u00a0»');
  assert.equal(closing(' e à noite (sim).'), '');
  assert.equal(closing(''), '');
});
