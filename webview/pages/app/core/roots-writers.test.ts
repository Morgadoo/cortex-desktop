/**
 * Guards the rule that only Settings → Permissions changes what every chat can reach: the list of
 * folders open to every chat (`allowFolder`) and the account-wide write and shell switches. A Code folder, a
 * worktree, a composer folder or a task's watched folder belongs to one chat (or task) and must
 * never be added there as a side effect.
 */
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { cwd } from 'node:process';
import test from 'node:test';

// The tests are bundled into a temporary folder and run from the repository's root.
const APP = join(cwd(), 'webview', 'pages', 'app');
const ALLOWED = ['settings/permissions.ts'];
const GLOBAL = ['filesystem_allowed_roots', 'filesystem_write_enabled', 'bash_enabled', 'always_ask_to_send'];

/** Every interface source file, as a path under `pages/app` with `/` separators. */
function sources(): string[] {
  return readdirSync(APP, { recursive: true, withFileTypes: true })
    .filter((e) => e.isFile() && e.name.endsWith('.ts') && !e.name.endsWith('.test.ts') && !e.parentPath.includes('generated'))
    .map((e) => relative(APP, join(e.parentPath, e.name)).split(sep).join('/'));
}

/** Lines of `code` that change one of the shared settings: assign, push, splice, unshift. */
function writes(code: string): string[] {
  const field = GLOBAL.join('|');
  const pattern = new RegExp(`\\.(${field})\\s*(=(?!=)|\\.(push|splice|unshift|pop|shift)\\()|\\[['"](${field})['"]\\]\\s*=(?!=)`);
  return code.split('\n').filter((line) => pattern.test(line));
}

test('the scan finds a write when there is one', () => {
  assert.equal(writes('settings.filesystem_allowed_roots.push(dir);').length, 1);
  assert.equal(writes('s.bash_enabled = true;').length, 1);
  assert.equal(writes("s['filesystem_write_enabled'] = v;").length, 1);
  assert.equal(writes('if (s.bash_enabled === true) {}').length, 0);
  assert.equal(writes('const roots = settings.filesystem_allowed_roots;').length, 0);
});

test('only Settings lets every chat read a folder', () => {
  const callers = (call: RegExp) => sources().filter((file) => call.test(readFileSync(join(APP, file), 'utf8')));
  assert.deepEqual(callers(/api\.allowFolder\(/), ['settings/allowed-folders.ts']);
  assert.deepEqual(callers(/chooseFolder\('every-chat'\)/), ALLOWED);
});

test('only the permissions page writes the global folder list', () => {
  const files = sources();
  assert.ok(files.includes('settings/permissions.ts'), `scanned ${APP}`);
  const offenders = files.filter((file) => !ALLOWED.includes(file)).flatMap((file) => writes(readFileSync(join(APP, file), 'utf8')).map((line) => `${file}: ${line.trim()}`));
  assert.deepEqual(offenders, []);
});
