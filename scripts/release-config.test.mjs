/** What a release must keep: updates bound to their version. */
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';

const read = (file) => readFileSync(new URL(`../${file}`, import.meta.url), 'utf8');

test('the updater refuses a package that was signed for another version', () => {
  assert.equal(JSON.parse(read('src-tauri/tauri.conf.json')).plugins.updater.requireSignedVersion, true);
});
