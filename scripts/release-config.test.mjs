/** What a release must keep: updates bound to their version, links that exist, and Linux alone unless asked. */
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';

const read = (file) => readFileSync(new URL(`../${file}`, import.meta.url), 'utf8');

test('the updater refuses a package that was signed for another version', () => {
  assert.equal(JSON.parse(read('src-tauri/tauri.conf.json')).plugins.updater.requireSignedVersion, true);
});

test('the Preview channel links to the files of its own release', () => {
  const command = /^ *(sed .* > channel\/preview\.json)$/m.exec(read('.github/workflows/release.yml'))[1];
  const folder = mkdtempSync(join(tmpdir(), 'preview-'));
  const url = (release) => `https://github.com/o/r/releases/${release}/cortex_amd64.AppImage`;
  try {
    mkdirSync(join(folder, 'channel'));
    writeFileSync(join(folder, 'channel/latest.json'), JSON.stringify({ a: url('latest/download'), b: url('latest/download') }));
    execFileSync('bash', ['-ec', command], { cwd: folder, env: { ...process.env, GITHUB_REF_NAME: 'v0.6.0-beta.4' } });
    const own = url('download/v0.6.0-beta.4');
    assert.deepEqual(JSON.parse(readFileSync(join(folder, 'channel/preview.json'), 'utf8')), { a: own, b: own });
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

test('a tag builds Linux alone, and the others only when the repository asks', () => {
  const step = /id: systems\n[\s\S]*?run: \|\n([\s\S]*?)\n\s*\n? {6}- name:/.exec(read('.github/workflows/release.yml'))[1];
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
