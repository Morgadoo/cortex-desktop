import assert from 'node:assert/strict';
import test from 'node:test';
import { parseRunReport, runEnd, streams, wasStopped } from './run-report';
import { readFileSync } from 'node:fs';

test('mixed Bash output stacks labelled streams without wrapping long paths', () => {
  assert.deepEqual(streams({ stderr: 'warning', stdout: 'path:'.repeat(100) }), ['stdout', 'stderr']);
  assert.deepEqual(streams({ stderr: 'warning', stdout: '\n' }), ['stderr']);
  const css = readFileSync('webview/styles/app/chat/code-runs.css', 'utf8');
  assert.match(css, /\.run-streams pre\s*\{[^}]*white-space: pre;[^}]*overflow-x: auto/);
});

test("a task's run, which reports no files, reads as a run with none", () => {
  const shell = JSON.stringify({ command: 'python3 - <<EOF', exit_code: 0, isolation: 'bubblewrap', stdout: 'ok\n', stderr: '' });
  const report = parseRunReport(shell);
  assert.deepEqual(report?.files, []);
  assert.equal(report?.stdout, 'ok\n');
  assert.equal(report?.language, '', 'the call names the language');
});

test('a sandbox run keeps its files, and what is not JSON reads as nothing', () => {
  const run = JSON.stringify({ language: 'python', exit_code: 1, timed_out: false, seconds: 1, stdout: '', stderr: 'x', files: [{ name: 'a.png', bytes: 3, new: true }], isolated: true });
  assert.equal(parseRunReport(run)?.files.length, 1);
  assert.equal(parseRunReport('not json'), null);
  assert.equal(parseRunReport(null), null);
});

test('a call the person stopped is told apart from one that failed', () => {
  const engine = readFileSync('src-tauri/src/chat/turn/engine.rs', 'utf8');
  const said = engine.match(/fn cancelled_outcome\(\)[^}]*Outcome::err\("([^"]+)"\)/)?.[1] ?? '';
  assert.equal(wasStopped({ isError: true, output: said }), true, 'the sentence the engine leaves');
  assert.equal(wasStopped({ isError: true, output: 'No such file' }), false);
  assert.equal(wasStopped({ isError: false, output: said }), false, 'a run that printed it');
  assert.equal(wasStopped({ isError: false, output: null }), false);
});

test('a command that ended with an error failed, although the tool itself worked', () => {
  assert.equal(runEnd({ isError: false }, { exit_code: 0, timed_out: false }), 'ok');
  assert.equal(runEnd({ isError: false }, { exit_code: 2, timed_out: false }), 'failed');
  const said = (exit_code: number, stdout = '', stderr = '') => runEnd({ isError: false }, { exit_code, timed_out: false, stdout, stderr });
  assert.equal(said(1), 'nothing', 'grep without a match');
  assert.deepEqual([said(1, '2 tests failed'), said(1, '', 'no such file'), said(2)], ['failed', 'failed', 'failed']);
  assert.equal(runEnd({ isError: true }, { exit_code: 1, timed_out: false }), 'failed', 'the tool itself says so');
  assert.equal(runEnd({ isError: false }, { exit_code: null, timed_out: false }), 'failed', 'ended by a signal');
  assert.equal(runEnd({ isError: false }, { exit_code: null, timed_out: true }), 'timed-out');
  assert.equal(runEnd({ isError: true }, null), 'failed');
  assert.equal(runEnd({ isError: false }, null), 'ok');
});
