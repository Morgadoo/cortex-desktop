/** The head of a finished block of writing names what it is, not work still going on. */
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { cwd } from 'node:process';
import test from 'node:test';

test('a finished letter is not headed as still being written', () => {
  const source = readFileSync(join(cwd(), 'webview/pages/app/ui/markdown.ts'), 'utf8');
  const head = source.match(/class: 'writing-head' \}.*?h\('span', \{ class: 'app-text' \}, '([^']+)'\)/);
  // "Writing" is the label of a step in progress (`chat/tool-labels.ts`), and translates as one.
  assert.equal(head?.[1], 'Text');
});
