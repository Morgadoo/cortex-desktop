/** What a release must keep: updates bound to their version, and Linux alone unless asked. */
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';

const read = (file) => readFileSync(new URL(`../${file}`, import.meta.url), 'utf8');

test('the updater refuses a package that was signed for another version', () => {
  assert.equal(JSON.parse(read('src-tauri/tauri.conf.json')).plugins.updater.requireSignedVersion, true);
});

test('a tag builds Linux alone, and the others only when the repository asks', () => {
  const step = /id: systems\n[\s\S]*?run: \|\n((?: {10}.*\n)+)/.exec(read('.github/workflows/release.yml'))[1];
  const folder = mkdtempSync(join(tmpdir(), 'systems-'));
  const systems = (asked) => {
    const out = join(folder, `out-${asked}`);
    execFileSync('bash', ['-eo', 'pipefail', '-c', step], { env: { ...process.env, ALL: asked, GITHUB_OUTPUT: out } });
    return JSON.parse(readFileSync(out, 'utf8').replace('matrix=', '')).include.map((system) => system.name);
  };
  try {
    for (const asked of ['', 'false']) assert.deepEqual(systems(asked), ['Linux']);
    assert.deepEqual(systems('true'), ['Linux', 'macOS Apple silicon', 'macOS Intel', 'Windows']);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});
