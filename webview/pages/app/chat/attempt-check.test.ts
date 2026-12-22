/** Every state of a task's check has its words, and only one of them reads as a success. */
import assert from 'node:assert/strict';
import test from 'node:test';
import { checkWords, notChecking, opensDetails } from './attempt-check';
import type { AttemptCheck, CheckOutcome, TaskCheck } from '../core/generated/ipc';

const result = (outcome: CheckOutcome, more: Partial<AttemptCheck> = {}): AttemptCheck => ({
  command: 'npm test',
  tree: 'a',
  outcome,
  exitCode: 0,
  corrected: false,
  judging: [],
  judgingTotal: 0,
  output: null,
  conversationId: 'c',
  run: 'r',
  at: '2026-01-01T00:00:00Z',
  seconds: 2,
  ...more,
});
const view = (more: Partial<TaskCheck>): TaskCheck => ({ command: 'npm test', suggestion: null, result: null, current: true, ...more });
const changedTest = { judging: ['a.test.js'], judgingTotal: 1 };

const ROWS: [string, TaskCheck, string, string, RegExp][] = [
  ['passed', view({ result: result('passed') }), 'Passed', 'success', /tests passed on these files\.$/],
  ['passed after a correction', view({ result: result('passed', { corrected: true }) }), 'Passed', 'success', /after one correction/],
  ['passed with changed tests', view({ result: result('passed', changedTest) }), 'Look first', 'warning', /tests or their settings changed too/],
  ['failed', view({ result: result('failed') }), 'Failed', 'danger', /tests are failing\.$/],
  ['failed after the correction', view({ result: result('failed', { corrected: true }) }), 'Failed', 'danger', /still failing after one correction/],
  ['timed out', view({ result: result('timedOut') }), 'Not finished', 'warning', /took too long/],
  ['files moved', view({ result: result('filesMoved') }), 'Not finished', 'warning', /does not count/],
  ['no sandbox', view({ result: result('noSandbox') }), 'Not checked', 'neutral', /cannot isolate/],
  ['not allowed', view({ result: result('notAllowed') }), 'Not checked', 'neutral', /not allowed/],
  ['a program is missing', view({ result: result('notFound') }), 'Not checked', 'neutral', /program or package/],
  ['an error', view({ result: result('error') }), 'Not checked', 'neutral', /could not start/],
  ['no result', view({}), 'Not checked', 'neutral', /have not been checked/],
  ['no command', view({ command: null, suggestion: 'npm test' }), 'Not checked', 'neutral', /No check is set up/],
];

test('each state has its badge and one sentence', () => {
  for (const [name, check, badge, tone, text] of ROWS) {
    const said = checkWords(check);
    assert.deepEqual([said.badge, said.tone], [badge, tone], name);
    assert.match(said.text, text, name);
  }
});

test('an answer to older files never reads as their result', () => {
  for (const [name, check] of ROWS) {
    if (!check.result) continue;
    const old = { ...check, current: false };
    assert.equal(checkWords(old).badge, 'Out of date', name);
    assert.equal(opensDetails(old), false, name);
  }
});

test('a task run by an external agent says the app will not check it, unless a result covers its files', () => {
  for (const [name, check] of ROWS) {
    assert.equal(notChecking(check, false), null, name);
    assert.equal(notChecking(check, true) === null, !!check.result, name);
    assert.match(notChecking({ ...check, current: false }, true) ?? '', /external agent/, name);
  }
});

test('no sentence blames the change, and a failure opens its details', () => {
  for (const [name, check] of ROWS) {
    assert.equal(/assistant|your change|broke/i.test(checkWords(check).text), false, name);
    assert.equal(opensDetails(check), check.result?.outcome === 'failed', name);
  }
});
