import assert from 'node:assert/strict';
import test from 'node:test';
import { hidePseudoCalls } from './pseudo-calls';

const CALL = '[called tool bash__run with {"command":"cat > a.mjs <<\'EOF\'\\nexport const x = [1, {\\"y\\": \\"}]\\"}];\\nEOF","timeout":120000}]';

test('a tool call written as text is left out of the answer', () => {
  assert.equal(hidePseudoCalls(`I run the real script.${CALL}`), 'I run the real script.');
  assert.equal(hidePseudoCalls(`Before.${CALL}\n\nAfter.`), 'Before.\n\nAfter.');
});

test('one still being written is hidden from where it starts', () => {
  assert.equal(hidePseudoCalls('Now I check. [called tool bash__run with {"command":"ls'), 'Now I check.');
  assert.equal(hidePseudoCalls('Now I check. [called tool bash__ru'), 'Now I check. [called tool bash__ru');
});

test('other text is kept as it is', () => {
  for (const text of ['A normal answer.', 'It said [called it] and moved on.', 'Use `[called tool x]` literally?']) assert.equal(hidePseudoCalls(text), text);
});
