/** The refusals the window knows are the backend's, and a gap is said with or without its number. */
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { cwd } from 'node:process';
import test from 'node:test';
import { gapSentence, holeSentence, recordRefusal } from './record';

const backend = readFileSync(join(cwd(), 'src-tauri', 'src', 'chat', 'models', 'egress', 'receipt.rs'), 'utf8');

test('every refusal the backend gives for want of a record is shown as it is', () => {
  const said = [...backend.matchAll(/ui_text\("(Cortex keeps [^"]+)"\)/g)].map((m) => m[1]!);
  assert.equal(said.length, 4);
  for (const sentence of said) assert.equal(recordRefusal(`Error: ${sentence}`), sentence);
  assert.equal(recordRefusal('The speech service answered with status 500'), null);
});

test('a gap whose number is not known says some activity, never a number', () => {
  const [since, until] = ['2026-03-03T10:00:00Z', '2026-03-05T10:00:00Z'];
  assert.match(gapSentence(since, until, null), /^Some activity was not recorded between /);
  assert.match(gapSentence(since, until, 3), /^3 actions were not recorded between /);
  assert.match(gapSentence(null, until, 1), /^1 action was not recorded before /);
});

test('a part that cannot be read is named by the days around it', () => {
  assert.match(holeSentence('2026-03-03T10:00:00Z', '2026-03-05T10:00:00Z'), /^Part of the log from .+ to .+ cannot be read\.$/);
  assert.equal(holeSentence(null, null), 'Part of the log cannot be read.');
});
