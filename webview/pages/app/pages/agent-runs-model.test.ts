/** Historical run details and the results reachable from each row. */
import assert from 'node:assert/strict';
import test from 'node:test';
import type { Agent, GalleryItem } from '../core/generated/ipc';
import { runBar, runModel, runOutputs, runPlace } from './agent-runs-model';

const agent = (over: Partial<Agent> = {}) => ({ id: 'a1', model: 'openai/gpt-x', think: false, machine: undefined, ...over }) as Agent;

function item(id: string, over: Partial<GalleryItem> = {}): GalleryItem {
  return {
    id,
    title: id,
    artifactType: 'document',
    chatId: 'c1',
    modified: '2026-12-18T10:00:00Z',
    agentRun: { agentId: 'a1', agentName: 'Ana', runId: `r-${id}`, trigger: 'manual', startedAt: '', endedAt: '' },
    ...over,
  } as GalleryItem;
}

test('a run runs in its code worktree, else on the agent’s machine, else on this computer', () => {
  assert.equal(runPlace(true, agent({ machine: {} as Agent['machine'] })), 'worktree');
  assert.equal(runPlace(false, agent({ machine: {} as Agent['machine'] })), 'machine');
  assert.equal(runPlace(false, agent()), 'computer');
  assert.equal(runPlace(false, undefined), 'computer');
});

test('the model is the chat’s, else the task’s, else the agent’s', () => {
  assert.equal(runModel({ model: 'x/chat' }, { model: 'x/task' }, { model: 'x/agent' }), 'x/chat');
  assert.equal(runModel({ model: null }, { model: 'x/task' }, { model: 'x/agent' }), 'x/task');
  assert.equal(runModel({ model: null }, undefined, { model: 'x/agent' }), 'x/agent');
  assert.equal(runModel(undefined, undefined, { model: null }), null);
});

test('changing the agent’s thinking setting cannot change a recorded effort', () => {
  for (const think of [true, false]) {
    const current = agent({ think });
    const chat = { id: 'c1', runStart: { model: 'x/original', effort: 'low', place: 'machine' } } as const;
    assert.equal(runBar(chat, current.id, []).start?.effort, 'low');
  }
});

test('a run’s outputs include its chat’s artifacts without a run, the report first and then the newest', () => {
  const items = [
    item('old-file', { artifactType: 'sheet', modified: '2026-12-18T09:00:00Z' }),
    item('report', { modified: '2026-12-18T08:00:00Z' }),
    item('new-file', { artifactType: 'image', modified: '2026-12-18T11:00:00Z' }),
    item('other-chat', { chatId: 'c2' }),
    item('other-agent', { agentRun: { agentId: 'a2', agentName: 'Rui', runId: 'r', trigger: 'manual', startedAt: '', endedAt: '' } }),
    item('by-hand', { agentRun: null, modified: '2026-12-18T07:00:00Z' }),
  ];
  const outputs = runOutputs('c1', 'a1', items);
  assert.deepEqual(
    outputs.map((o) => [o.id, o.report]),
    [
      ['report', true],
      ['new-file', false],
      ['old-file', false],
      ['by-hand', false],
    ]
  );
});

test('the report is the newest document; a run without one lists only its files', () => {
  const two = runOutputs('c1', 'a1', [item('first'), item('second', { modified: '2026-12-18T12:00:00Z' })]);
  assert.deepEqual(
    two.map((o) => [o.id, o.report]),
    [
      ['second', true],
      ['first', false],
    ]
  );
  assert.deepEqual(
    runOutputs('c1', 'a1', [item('pic', { artifactType: 'image' })]).map((o) => o.report),
    [false]
  );
});

test('a run that made nothing has an empty bar of outputs', () => {
  assert.deepEqual(runOutputs('c1', 'a1', []), []);
});

test('the bar puts the place, model, effort and outputs of one run together', () => {
  const start = { place: 'worktree', model: 'x/first', effort: 'deep' } as const;
  const chat = { id: 'c1', model: 'x/later', runStart: start };
  const bar = runBar(chat, agent().id, [item('report')]);
  assert.deepEqual(bar, { start, shown: [{ id: 'report', title: 'report', type: 'document', report: true }], more: [] });
});

test('older chats still show results without inferring any starting details', () => {
  const chat = { id: 'c1', model: 'x/latest', codeTaskId: 'task' };
  const bar = runBar(chat, agent({ think: true }).id, [item('report')]);
  assert.equal(bar.start, undefined);
  assert.equal(bar.shown.length, 1);
});

test('expansion reveals only this row’s remaining results, in order', () => {
  const items = ['a', 'b', 'c', 'd', 'e'].map((id) => item(id, { artifactType: 'image' }));
  const chat = { id: 'c1' };
  assert.deepEqual(runBar(chat, 'a1', items.slice(0, 4)).more, []);
  const { shown, more } = runBar(chat, 'a1', [...items, item('other', { chatId: 'c2' }), item('report')]);
  assert.deepEqual(
    shown.map((o) => o.id),
    ['report', 'a', 'b', 'c']
  );
  assert.deepEqual(
    more.map((o) => o.id),
    ['d', 'e']
  );
});

test('beside a routine’s recorded runs, the rest of its chat keeps its files without a guessed report', () => {
  const items = [
    item('listed-report', { modified: '2026-12-18T12:00:00Z' }),
    item('by-hand', { agentRun: null, modified: '2026-12-18T11:00:00Z' }),
    item('picture', { artifactType: 'image' }),
    item('salaries', { classification: 'confidential' }),
    item('contract', { classification: 'restricted' }),
  ];
  assert.deepEqual(
    runOutputs('c1', 'a1', items, { listed: new Set(['listed-report']) }).map((o) => [o.id, o.report]),
    [
      ['by-hand', false],
      ['picture', false],
    ]
  );
  assert.equal(runOutputs('c1', 'a1', items).length, 5, 'an ordinary chat of the agent keeps its whole bar');
});
