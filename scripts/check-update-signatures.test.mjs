/** The guard on a release's signatures, with made-up ones: only their text matters here. */
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const script = fileURLToPath(new URL('check-update-signatures.mjs', import.meta.url));
const signature = (fields, untrusted = 'signature from tauri secret key') => Buffer.from(`untrusted comment: ${untrusted}\nbWFkZSB1cA==\ntrusted comment: timestamp:1\tfile:cortex.AppImage${fields}\nbWFkZSB1cA==\n`).toString('base64');
const good = signature('\tversion:0.7.0-beta.1');

function check(manifest, version = '0.7.0-beta.1') {
  const folder = mkdtempSync(join(tmpdir(), 'signatures-'));
  try {
    writeFileSync(join(folder, 'latest.json'), JSON.stringify(manifest));
    return spawnSync(process.execPath, [script, join(folder, 'latest.json'), version], { encoding: 'utf8' });
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
}
const release = (...signatures) => ({ version: '0.7.0-beta.1', platforms: Object.fromEntries(signatures.map((s, i) => [`system-${i}`, { signature: s, url: 'x' }])) });

test('signatures that all name the release’s version pass', () => {
  const done = check(release(good, good));
  assert.equal(done.status, 0, done.stderr);
});

test('one signature with no version, or another one, stops the release', () => {
  for (const [bad, says] of [
    [signature(''), /system-1 names no version/],
    [signature('\tversion:0.6.0'), /system-1 names version:0\.6\.0/],
    [signature('\tversion:0.7.0-beta.10'), /system-1 names/],
    // The first line of a signature is not signed, so a version there does not count.
    [signature('', 'x\tversion:0.7.0-beta.1'), /system-1 names no version/],
    ['', /system-1 names no version/],
  ]) {
    const done = check(release(good, bad));
    assert.equal(done.status, 1);
    assert.match(done.stderr, says);
  }
});

test('a manifest with no update, for another version or with no signature stops it', () => {
  assert.notEqual(check({ version: '0.7.0-beta.1', platforms: {} }).status, 0);
  assert.notEqual(check({ message: 'Not Found' }).status, 0);
  assert.notEqual(check({ ...release(good), version: '0.7.0' }).status, 0);
  assert.notEqual(check({ version: '0.7.0-beta.1', platforms: { linux: {} } }).status, 0);
  assert.notEqual(check(release(good), '').status, 0);
});

test('the release checks them before it is published', () => {
  const workflow = readFileSync(new URL('../.github/workflows/release.yml', import.meta.url), 'utf8');
  const guard = workflow.indexOf('node scripts/check-update-signatures.mjs');
  assert.ok(guard > 0 && guard < workflow.indexOf('gh release create "$GITHUB_REF_NAME"'));
});
