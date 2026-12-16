import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { cwd } from 'node:process';
import test from 'node:test';
import { BUILTIN_WORKFLOW_TEXT } from './builtin-workflows';

test('the list holds exactly the built-in workflows’ text from the backend', () => {
  const rust = readFileSync(join(cwd(), 'src-tauri', 'src', 'chat', 'automation', 'workflows.rs'), 'utf8');
  const body = rust.slice(rust.indexOf('fn builtins()'), rust.indexOf('/// The user'));
  assert.ok(body.length > 0, 'workflows.rs has no builtins()');
  const shipped = [...body.matchAll(/"((?:[^"\\]|\\.)*)"/g)].map((m) => m[1]!).filter((s) => !s.startsWith('builtin-'));
  assert.deepEqual([...BUILTIN_WORKFLOW_TEXT].sort(), shipped.sort());
});
