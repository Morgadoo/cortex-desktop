/** Activity has one row per task or chat; its earlier replies are inside it and none is lost. */
import assert from 'node:assert/strict';
import test from 'node:test';
import type { CodeTask, ConversationSummary, LiveRun } from '../core/generated/ipc';
import { foldAttempts, type WorkGroups, type WorkRow } from './activity-attempts';
import { activityList, type ActivityInput } from './activity-model';

const NOW = Date.parse('2026-12-17T12:00:00Z');
const hoursAgo = (h: number) => new Date(NOW - h * 3_600_000).toISOString();

const run = (id: string, conversationId: string | null, hours: number, over: Partial<LiveRun> = {}) =>
  ({
    id,
    origin: 'app',
    kind: 'chat',
    state: 'done',
    title: 'Report',
    model: null,
    startedAt: hoursAgo(hours),
    heartbeatAt: hoursAgo(hours),
    endedAt: hoursAgo(hours),
    conversationId,
    interrupted: false,
    control: false,
    waiting: null,
    workspace: null,
    ...over,
  }) as unknown as LiveRun;

const task = (id: string, conversations: string[], over: Partial<CodeTask> = {}) => ({ id, title: 'Report', conversations, lastRun: null, pr: null, merged: null, ...over }) as CodeTask;

const input = (over: Partial<ActivityInput>): ActivityInput => ({ approvals: [], live: new Map(), conversations: [], agents: [], tasks: [], codeTasks: [], approveInline: true, ...over });

function fold(data: ActivityInput, itself: string[] = []): WorkGroups {
  const groups = activityList(data, NOW);
  const folded = foldAttempts(groups, data);
  // Whatever the case, every row of the list is still there exactly once, but for the reply a row is about.
  const all = (list: WorkRow[]) => list.flatMap((r) => [r.key, ...(r.earlier ?? []).map((e) => e.key)]);
  assert.deepEqual(
    Object.values(folded).flatMap(all).sort(),
    Object.values(groups)
      .flatMap(all)
      .filter((key) => !itself.includes(key))
      .sort()
  );
  return folded;
}

const shape = (rows: WorkRow[]) => rows.map((r) => [r.runId ?? r.codeTaskId ?? r.conversationId, (r.earlier ?? []).map((e) => e.runId)]);

test('after a restart, a task that waits has one row, with its earlier reply inside', () => {
  const lastRun = { end: 'noChanges', at: hoursAgo(1), changes: null, limit: 'cost', conversationId: 'b', runId: 'last' } as CodeTask['lastRun'];
  const groups = fold(
    input({
      codeTasks: [{ task: task('k', ['a', 'b'], { lastRun }), activity: { kind: 'needsYou', reason: 'limit' } }],
      liveRuns: [run('last', 'b', 1, { state: 'stopped' }), run('first', 'a', 2)],
    })
  );
  assert.deepEqual(shape(groups.needsYou), [['k', ['first']]]);
  assert.deepEqual(groups.done, []);
  assert.equal(groups.needsYou[0]?.earlier?.[0]?.kind, 'finished');
});

test('a chat with no other row is its newest reply, with the others inside, newest first', () => {
  const groups = fold(input({ liveRuns: [run('one', 'c', 3), run('three', 'c', 1), run('two', 'c', 2), run('other', 'd', 2.5)] }));
  assert.deepEqual(shape(groups.done), [
    ['three', ['two', 'one']],
    ['other', []],
  ]);
});

test('an old reply goes into a recent row, and a task with no row of its own still has one', () => {
  const groups = fold(input({ codeTasks: [{ task: task('k', ['a', 'b']), activity: { kind: 'idle' } }], liveRuns: [run('new', 'b', 1), run('old', 'a', 24 * 9)] }));
  assert.deepEqual(shape(groups.done), [['new', ['old']]]);
  assert.deepEqual(groups.older, []);
});

test('the same title never joins two tasks', () => {
  const groups = fold(
    input({
      codeTasks: ['k', 'l'].map((id) => ({ task: task(id, [`chat-${id}`]), activity: { kind: 'running' as const } })),
      liveRuns: [run('of-l', 'chat-l', 1), run('of-k', 'chat-k', 2)],
    })
  );
  assert.deepEqual(shape(groups.working), [
    ['k', ['of-k']],
    ['l', ['of-l']],
  ]);
});

test('work started elsewhere, or that still runs, keeps its own row', () => {
  const groups = fold(
    input({
      codeTasks: [{ task: task('k', ['a']), activity: { kind: 'running' } }],
      liveRuns: [run('terminal', 'a', 1, { origin: 'terminal' }), run('external', 'a', 2, { origin: 'external' }), run('app', 'a', 3), run('unknown', null, 4)],
    })
  );
  assert.deepEqual(shape(groups.working), [['k', ['app']]]);
  assert.deepEqual(shape(groups.done), [
    ['terminal', []],
    ['external', []],
    ['unknown', []],
  ]);
});

test('the reply a row is about is not said again inside it', () => {
  const chat = (id: string) => ({ id, title: 'x', archived: false, agentId: 'g', taskId: null, unread: false, model: null, confidential: false, updatedAt: hoursAgo(1) }) as unknown as ConversationSummary;
  const agents = [{ id: 'g', name: 'Iris', model: 'x/y' }] as unknown as ActivityInput['agents'];
  const one = fold(input({ conversations: [chat('c')], agents, liveRuns: [run('only', 'c', 1)] }), ['run:only']);
  assert.deepEqual(shape(one.done), [['c', []]]);
  assert.equal(one.done[0]?.title, 'Iris');
  const two = fold(input({ conversations: [chat('c')], agents, liveRuns: [run('last', 'c', 1), run('first', 'c', 2)] }), ['run:last']);
  assert.deepEqual(shape(two.done), [['c', ['first']]]);
  // It ended another way than the row says: that is news, and stays.
  const stopped = fold(input({ conversations: [chat('c')], agents, liveRuns: [run('stopped', 'c', 1, { state: 'stopped' })] }));
  assert.deepEqual(shape(stopped.done), [['c', ['stopped']]]);

  const lastRun = { end: 'changes', at: hoursAgo(1), changes: 2, runId: 'last', conversationId: 'a' } as unknown as CodeTask['lastRun'];
  const liveRuns = [run('last', 'a', 1), run('first', 'a', 2)];
  const review = fold(input({ codeTasks: [{ task: task('k', ['a'], { lastRun }), activity: { kind: 'toReview' } }], liveRuns }), ['run:last']);
  assert.deepEqual(shape([...review.toReview, ...review.done]), [['k', ['first']]]);
  // Working on the next message: both have ended before it.
  const working = fold(input({ codeTasks: [{ task: task('k', ['a'], { lastRun }), activity: { kind: 'running' } }], liveRuns }));
  assert.deepEqual(shape(working.working), [['k', ['last', 'first']]]);
});

test('an ended reply names its chat, so it opens there; a run from outside does not', () => {
  const groups = fold(input({ liveRuns: [run('new', 'c', 1), run('old', 'c', 2), run('terminal', 't', 3, { origin: 'terminal' })] }));
  assert.deepEqual(
    groups.done.map((r) => [r.conversationId, (r.earlier ?? []).map((e) => e.conversationId)]),
    [
      ['c', ['c']],
      [null, []],
    ]
  );
});
