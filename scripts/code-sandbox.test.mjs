/** Check the CI and IPC boundaries that the isolated Git and terminal fixtures cannot exercise. */
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';

const source = (path) => readFileSync(new URL(`../${path}`, import.meta.url), 'utf8');

test('the Rust jobs require real Bubblewrap coverage', () => {
  const job = source('.github/workflows/ci.yml')
    .split('\n  rust:\n')[1]
    .split(/\n {2}\w[\w-]*:\n/)[0];
  assert.match(job, /^ {4}env:\n {6}CORTEX_REQUIRE_BWRAP: ['"]?1['"]?$/m);
  assert.match(job, /apt-get [^\n]*install[^\n]*(?:\\\n[^\n]*)*\bbubblewrap\b/);
});

test('reading changes leaves terminals alone and publication waits for task writers', () => {
  const commands = ['code_commands', 'code_task_commands'].map((name) => source(`src-tauri/src/chat/commands/${name}.rs`)).join('\n');
  const body = (name) => commands.split(`fn chat_${name}(`)[1].split('\n}')[0];
  assert.doesNotMatch(body('code_changes'), /stop_for_review|stop_task_writers/);
  for (const name of ['code_commit', 'code_pull_request', 'task_pr_open', 'task_push', 'task_merge']) {
    assert.match(body(name), /stop_task_writers\([^;]+\.await\?;/, name);
  }
});
