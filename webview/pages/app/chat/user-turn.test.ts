/**
 * A sent message is the person's own text, which is never translated. The app's own words inside
 * it are translated only when marked as the app's (`core/i18n.ts`).
 */
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { cwd } from 'node:process';
import test from 'node:test';

test('the line count of an attached file and the searched mark are translated', () => {
  const source = readFileSync(join(cwd(), 'webview/pages/app/chat/user-turn.ts'), 'utf8');
  const notes = [...source.matchAll(/h\('small', \{ class: '([^']*)' \}/g)].map((m) => m[1]!);
  assert.equal(notes.length, 2);
  for (const note of notes) assert.match(note, /\bapp-text\b/);
});
