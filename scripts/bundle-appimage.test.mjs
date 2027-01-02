/** The AppImage is bundled with Debian's WebKit, and says it where a system is too old for it. */
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, test } from 'node:test';

const read = (file) => readFileSync(new URL(`../${file}`, import.meta.url), 'utf8');
const bin = mkdtempSync(join(tmpdir(), 'old-system-'));
after(() => rmSync(bin, { recursive: true, force: true }));

test('a system with an older glibc gets a message and no start, and a newer one starts', () => {
  const start = (glibc) => {
    for (const [name, text] of [
      ['getconf', `echo "glibc ${glibc}"`],
      ['zenity', `printf '%s' "\${@: -1}" > ${bin}/shown; exit 1`],
    ]) {
      writeFileSync(join(bin, name), `#!/bin/bash\n${text}\n`);
      chmodSync(join(bin, name), 0o755);
    }
    return spawnSync('bash', ['--norc', '-c', `set -e\n${read('scripts/appimage-old-system.sh')}\necho started`], { encoding: 'utf8', env: { PATH: `${bin}:${process.env.PATH}` } });
  };
  for (const glibc of ['2.35', '2.36', '2.4']) {
    const run = start(glibc);
    assert.deepEqual([run.status, run.stdout], [1, ''], glibc);
    assert.match(run.stderr, /needs Ubuntu 24\.04, Debian 13, Fedora 40 or newer/);
    assert.equal(readFileSync(join(bin, 'shown'), 'utf8'), run.stderr.trim());
  }
  for (const glibc of ['2.39', '2.41', '3.0']) assert.deepEqual([start(glibc).status, start(glibc).stdout], [0, 'started\n'], glibc);
});

test('no workflow makes an AppImage with the WebKit of its runner', () => {
  for (const [name, flag] of [
    ['release', '--bundles deb,rpm'],
    ['smoke', '--no-bundle'],
  ]) {
    const workflow = read(`.github/workflows/${name}.yml`);
    const build = workflow.indexOf('run: npx tauri build');
    assert.ok(workflow.slice(build).split('\n')[0].includes(`runner.os == 'Linux' && '${flag}'`), name);
    assert.ok(workflow.indexOf('run: scripts/bundle-appimage.sh --config') > build, name);
  }
});

test('the app asks for its AppImage by the name that the manifest gives it, which older copies do not know', () => {
  const name = /APPIMAGE_TARGET: &str = "(.*)"/.exec(read('src-tauri/src/updater.rs'))[1];
  assert.ok(read('scripts/release-manifest.mjs').includes(`AppImage$/, () => ['${name}']]`));
  assert.ok(!['linux-x86_64', 'linux-x86_64-appimage'].includes(name));
});
