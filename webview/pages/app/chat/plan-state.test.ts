import assert from 'node:assert/strict';
import test from 'node:test';
import type { Part } from '../core/api';
import { latestPlan, planProgress, planState } from './plan-state';

const plan = (...statuses: string[]): Part => ({
  kind: 'tool',
  callId: `plan-${statuses.join()}`,
  name: 'update_plan',
  arguments: { steps: statuses.map((status, i) => ({ text: `Step ${i + 1}`, status })) },
  output: 'Plan shown to the user.',
  isError: false,
});
const call = (output: string | null = 'ok'): Part => ({ kind: 'tool', callId: 'c', name: 'run_code', arguments: {}, output, isError: false });
const FRESH = plan('in_progress', 'pending', 'pending');
const KEPT = plan('done', 'in_progress', 'pending');

test('a plan nobody updates gives its size and marks no step', () => {
  const state = planState([FRESH, call(), call(null)], 0, true);
  assert.equal(state.current, null);
  assert.equal(planProgress(state), '3 steps');
});

test('a plan kept up to date counts what is done and marks the current step', () => {
  const state = planState([FRESH, call(), KEPT, call()], 2, true);
  assert.equal(state.current, 1);
  assert.equal(planProgress(state), '1 of 3 done');
});

test('a plan left behind keeps its ticks and drops the mark', () => {
  const calls = (n: number) => Array.from({ length: n }, () => call());
  assert.equal(planState([KEPT, ...calls(4)], 0, true).current, 1);
  const behind = planState([KEPT, ...calls(5)], 0, true);
  assert.equal(behind.current, null);
  assert.equal(behind.done, 1);
});

test('a finished reply has no step under way', () => {
  assert.equal(planState([KEPT], 0, false).current, null);
});

test('the latest plan is the one with the list', () => {
  assert.equal(latestPlan([FRESH, call(), KEPT, call()]), 2);
  assert.equal(latestPlan([call()]), -1);
});

test('a plan with a broken list has no steps', () => {
  const broken: Part = { ...(FRESH as Extract<Part, { kind: 'tool' }>), arguments: { steps: [null, { status: 'done' }, { text: 'One', status: 'done' }] } };
  assert.equal(planState([broken], 0, true).steps.length, 1);
  assert.equal(planState([{ ...broken, arguments: {} } as Part], 0, true).steps.length, 0);
});
