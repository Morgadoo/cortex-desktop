/** The removal script on throwaway homes, with a stand-in for the keyring and for the list of programs. */
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';

const script = fileURLToPath(new URL('../src-tauri/scripts/uninstall.sh', import.meta.url));
const id = 'io.github.morgadoo.cortex-desktop';
const homes = [];
after(() => homes.forEach((home) => rmSync(home, { recursive: true, force: true })));

const own = [`.config/${id}`, `.config/${id}-antes-da-v1-2027-01-02`, `.local/share/${id}`, `.cache/${id}`, `.var/app/${id}`];
const others = ['.config/other', `.config/${id}.bak`, `.config/my-${id}`, `.local/share/${id}-notes`, '.var/app/other', 'Documents', '.config/autostart'];

function home() {
  const dir = mkdtempSync(join(tmpdir(), 'uninstall home-'));
  homes.push(dir);
  for (const folder of [...own, ...others]) {
    mkdirSync(join(dir, folder), { recursive: true });
    writeFileSync(join(dir, folder, 'file'), 'x');
  }
  writeFileSync(join(dir, '.config/autostart/Cortex.desktop'), 'x');
  // A link inside Cortex's folder to the person's own: the link goes, and what it points to stays.
  symlinkSync(join(dir, 'Documents'), join(dir, own[0], 'link'));
  mkdirSync(join(dir, 'bin'));
  const program = (name, text) => {
    writeFileSync(join(dir, 'bin', name), `#!/bin/bash\n${text}\n`);
    chmodSync(join(dir, 'bin', name), 0o755);
  };
  program('pgrep', '[ -e "$HOME/running" ]');
  program(
    'secret-tool',
    `echo "$*" >> "$HOME/asked"
case $1 in
  clear) [ -e "$HOME/locked" ] || rm -f "$HOME/key" ;;
  search) [ ! -e "$HOME/key" ] || echo "secret = made-up-value" ;;
esac`
  );
  writeFileSync(join(dir, 'key'), 'x');
  return dir;
}

const run = (dir, input = '', args = [], env = {}) => spawnSync('bash', [script, ...args], { input, encoding: 'utf8', env: { PATH: `${join(dir, 'bin')}:${process.env.PATH}`, HOME: dir, ...env } });
const left = (dir, folders) => folders.filter((folder) => existsSync(join(dir, folder)));
const linux = { skip: process.platform !== 'linux' };

test('two times yes deletes Cortex’s folders and keys, and nothing else', linux, () => {
  const dir = home();
  const done = run(dir, 'yes\nyes\n');
  assert.equal(done.status, 0, done.stderr);
  assert.deepEqual(left(dir, own), []);
  assert.deepEqual(left(dir, others), others);
  assert.ok(existsSync(join(dir, 'Documents/file')));
  assert.ok(!existsSync(join(dir, 'key')));
  for (const line of readFileSync(join(dir, 'asked'), 'utf8').trim().split('\n')) assert.ok(line.endsWith(`service ${id}`), line);
  assert.match(done.stdout, /autostart\/Cortex\.desktop/);
  assert.ok(!(done.stdout + done.stderr).includes('made-up-value'));
});

test('anything but yes, no answer and --dry-run delete nothing', linux, () => {
  for (const [input, args] of [
    ['', []],
    ['y\n', []],
    ['no\nyes\n', []],
    ['yes\nyes\n', ['--dry-run']],
  ]) {
    const dir = home();
    const done = run(dir, input, args);
    assert.equal(done.status, 0, done.stderr);
    assert.match(done.stdout, /Nothing was deleted/);
    assert.deepEqual(left(dir, own), own);
    assert.ok(existsSync(join(dir, 'key')) && !existsSync(join(dir, 'asked')));
  }
});

test('the keys can stay, and a locked keyring is told', linux, () => {
  const kept = home();
  assert.equal(run(kept, 'yes\nno\n').status, 0);
  assert.ok(existsSync(join(kept, 'key')));
  const locked = home();
  writeFileSync(join(locked, 'locked'), '');
  const done = run(locked, 'yes\nyes\n');
  assert.equal(done.status, 1);
  assert.match(done.stderr, /could not all be deleted/);
  assert.ok(!(done.stdout + done.stderr).includes('made-up-value'));
});

test('it stops while Cortex runs, without a home, and on an option it does not know', linux, () => {
  const dir = home();
  assert.equal(run(dir, 'yes\nyes\n', ['--yes']).status, 2);
  assert.equal(run(dir, 'yes\nyes\n', [], { HOME: '/' }).status, 1);
  assert.equal(run(dir, 'yes\nyes\n', [], { HOME: '' }).status, 1);
  writeFileSync(join(dir, 'running'), '');
  assert.equal(run(dir, 'yes\nyes\n').status, 1);
  assert.deepEqual(left(dir, own), own);
});

test('the folders are where the person keeps such data, and a relative path is ignored', linux, () => {
  const dir = home();
  const moved = join(dir, 'elsewhere');
  mkdirSync(join(moved, id), { recursive: true });
  const done = run(dir, 'yes\nno\n', [], { XDG_CONFIG_HOME: moved, XDG_CACHE_HOME: 'relative' });
  assert.equal(done.status, 0, done.stderr);
  assert.ok(existsSync(moved) && !existsSync(join(moved, id)));
  assert.deepEqual(left(dir, own), own.slice(0, 2));
});
