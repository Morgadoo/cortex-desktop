// The conditions under which two dependency advisories do not concern Cortex (docs/releasing.md).
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const source = fileURLToPath(new URL('../src-tauri/', import.meta.url));
const rust = ['src', 'crates'].flatMap((folder) =>
  readdirSync(join(source, folder), { recursive: true })
    .filter((file) => file.endsWith('.rs') && !/(^|[\\/])target[\\/]/.test(file))
    .map((file) => readFileSync(join(source, folder, file), 'utf8'))
);

test('docx-rs only writes: its reader would use the older zip', () => {
  assert.ok(rust.some((text) => text.includes('docx_rs::')));
  assert.ok(!rust.some((text) => text.includes('read_docx')));
});

// package.json gives marp-core the app's newer KaTeX, but marp-core still carries the CSS of the
// KaTeX it was built with, whose class names differ: its math would draw wrong.
test('slides are drawn without math', () => {
  const uses = rust.flatMap((text) => text.match(/new Marp\([^)]*\)/g) ?? []);
  assert.ok(uses.length >= 2);
  for (const use of uses) assert.match(use, /\bmath: false\b/);
});
