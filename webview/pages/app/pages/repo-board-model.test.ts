/**
 * The repository board's model: each status in its column (R3.3's and R3.8's), a status event
 * moving a card, archived tasks hidden until asked for, the order in a column, and where the
 * arrow keys move the focus.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import { archivedCount, boardColumns, columnOf, homeGroups, homeState, lastActivity, moveFocus, type Column, visibleColumns } from './repo-board-model';
import { activityOf, applyTaskStatus, badge } from '../chat/code-status';
import type { CodeTask, ConversationSummary, TaskActivity } from '../core/generated/ipc';
import { confidentialTasks, taskConversation } from '../core/work-state';
import { state } from '../core/state';

// `changed()` redraws on the next frame; there is no frame here.
(globalThis as { requestAnimationFrame?: (f: () => void) => number }).requestAnimationFrame = () => 0;

function task(id: string, over: Partial<CodeTask> = {}): CodeTask {
  return {
    id,
    repoId: 'r',
    title: `Task ${id}`,
    branch: `cortex/${id}`,
    baseBranch: 'main',
    baseCommit: 'abc',
    worktree: `/wt/${id}`,
    state: 'active',
    conversations: [`chat-${id}`],
    snapshot: null,
    lastRun: null,
    pr: null,
    merged: null,
    closed: false,
    environment: { config: null, configHash: null, problem: null, ports: [], hidden: [], files: null, setup: 'none', seeded: [] },
    createdAt: '2026-12-10T00:00:00Z',
    updatedAt: '2026-12-10T00:00:00Z',
    ...over,
  } as CodeTask;
}

const ids = (columns: Record<Column, CodeTask[]>) => Object.fromEntries(Object.entries(columns).map(([c, ts]) => [c, ts.map((t) => t.id)]));

test('Code home counts each task once, moves live work and omits empty groups', () => {
  const tasks = [task('old', { state: 'archived' }), task('pr'), task('live'), task('lost', { state: 'orphan' }), task('new')];
  const statuses = new Map<string, TaskActivity>([
    ['live', { kind: 'running' }],
    ['pr', { kind: 'prOpen', ci: 'passing' }],
  ]);
  const groups = () => homeGroups(tasks, statuses).map(({ key, tasks }) => [key, tasks.map((t) => t.id)]);
  assert.deepEqual(groups(), [
    ['needsYou', ['lost', 'new']],
    ['running', ['live']],
    ['toReview', ['pr']],
    ['done', ['old']],
  ]);
  statuses.set('live', { kind: 'needsYou', reason: 'approval' });
  assert.deepEqual(groups(), [
    ['needsYou', ['live', 'lost', 'new']],
    ['toReview', ['pr']],
    ['done', ['old']],
  ]);
  assert.deepEqual(homeGroups([], statuses), []);
});

test('Code home distinguishes failures, queue positions and the different ways work ends', () => {
  const status = (activity: TaskActivity) => homeState(activity, task('a'));
  assert.equal(status({ kind: 'needsYou', reason: 'failed' }), 'failed');
  assert.equal(status({ kind: 'queued', position: 2 }), 'queued');
  assert.equal(status({ kind: 'merged' }), 'merged');
  assert.equal(status({ kind: 'closed' }), 'done');
  assert.equal(status({ kind: 'archived' }), 'archived');
});

test('each status maps to its column, the state of the shared vocabulary', () => {
  const ran = { lastRun: { end: 'noChanges', at: '', changes: null } } as const;
  const cases: [TaskActivity, Column, Partial<CodeTask>?][] = [
    [{ kind: 'queued', position: 1 }, 'queued'],
    // Never ran: it waits for the person to start it.
    [{ kind: 'idle' }, 'needsYou'],
    // Ran and left nothing to review: completed.
    [{ kind: 'idle' }, 'done', ran],
    [{ kind: 'running' }, 'working'],
    [{ kind: 'needsYou', reason: 'approval' }, 'needsYou'],
    [{ kind: 'needsYou', reason: 'question' }, 'needsYou'],
    // A failed run waits for no approval or answer: it was interrupted.
    [{ kind: 'needsYou', reason: 'failed' }, 'interrupted'],
    [{ kind: 'toReview' }, 'toReview'],
    [{ kind: 'archived' }, 'done'],
    // R3.8: a PR waits for review, whatever its checks say (its badge says that); merged is done;
    // an orphan's folder is gone.
    [{ kind: 'prOpen', ci: 'none' }, 'toReview'],
    [{ kind: 'prOpen', ci: 'running' }, 'toReview'],
    [{ kind: 'prOpen', ci: 'passing' }, 'toReview'],
    [{ kind: 'prOpen', ci: 'failing' }, 'toReview'],
    [{ kind: 'merged' }, 'done'],
    [{ kind: 'closed' }, 'done'],
    [{ kind: 'orphan' }, 'interrupted'],
  ];
  for (const [activity, column, over] of cases) assert.equal(columnOf(activity, task('x', over)), column, JSON.stringify(activity));
});

test('Interrupted shows only when a task is there', () => {
  const failed = task('f', { lastRun: { end: 'failed', at: '', changes: null } });
  const none = new Map<string, TaskActivity>();
  assert.deepEqual(visibleColumns(boardColumns('r', [task('a')], none, new Map(), false)), ['queued', 'working', 'needsYou', 'toReview', 'done']);
  assert.deepEqual(visibleColumns(boardColumns('r', [task('a'), failed], none, new Map(), false)), ['queued', 'working', 'needsYou', 'toReview', 'done', 'interrupted']);
});

test('a stopped card opens the right chat and stays private even if a different task chat is confidential', () => {
  const stopped = task('k', { conversations: ['main', 'second'], lastRun: { end: 'noChanges', at: '', changes: null, limit: 'steps', conversationId: 'second' } });
  const tasks = [stopped, task('other', { lastRun: { end: 'noChanges', at: '', changes: null } })];
  const statuses = new Map<string, TaskActivity>();
  const board = boardColumns('r', tasks, statuses, new Map(), false);
  assert.deepEqual(board.needsYou, [stopped]);
  const activity = activityOf(stopped, statuses);
  assert.equal(taskConversation(stopped, activity), 'second');
  assert.equal(badge(activity, stopped).title, 'Stopped at its step limit; Continue resumes.');
  assert.deepEqual([...confidentialTasks(tasks, [{ id: 'main', confidential: true } as ConversationSummary])], ['k']);
  assert.equal(confidentialTasks(tasks, []).size, 0);
});

test('three tasks in three states fill three columns; other repositories stay off', () => {
  const tasks = [task('a'), task('b'), task('c'), task('x', { repoId: 'other' })];
  const statuses = new Map<string, TaskActivity>([
    ['a', { kind: 'running' }],
    ['b', { kind: 'needsYou', reason: 'approval' }],
    ['c', { kind: 'toReview' }],
    ['x', { kind: 'running' }],
  ]);
  assert.deepEqual(ids(boardColumns('r', tasks, statuses, new Map(), false)), { queued: [], working: ['a'], needsYou: ['b'], toReview: ['c'], done: [], interrupted: [] });
});

test('a status event moves a card', () => {
  state.codeTasks = [task('a')];
  state.taskStatus = new Map();
  state.taskSeen = new Map();
  const column = () => Object.entries(ids(boardColumns('r', state.codeTasks, state.taskStatus, state.taskSeen, false))).find(([, list]) => list.includes('a'))?.[0];
  assert.equal(column(), 'needsYou');
  applyTaskStatus({ taskId: 'a', activity: { kind: 'running' }, lastRun: null }, 1000);
  assert.equal(column(), 'working');
  const lastRun = { end: 'changes', at: '2026-12-16T10:00:00Z', changes: { files: 2, additions: 12, deletions: 3 } } as const;
  applyTaskStatus({ taskId: 'a', activity: { kind: 'toReview' }, lastRun }, 2000);
  assert.equal(column(), 'toReview');
  // The event's last run (with its count) reaches the card; a queue position does not erase it.
  assert.deepEqual(state.codeTasks[0]!.lastRun, lastRun);
  applyTaskStatus({ taskId: 'a', activity: { kind: 'queued', position: 1 }, lastRun: null }, 3000);
  assert.equal(column(), 'queued');
  assert.deepEqual(state.codeTasks[0]!.lastRun, lastRun);
  assert.equal(state.taskSeen.get('a'), 3000);
});

test('archived tasks are hidden unless asked for, and then are done', () => {
  const tasks = [task('a'), task('z', { state: 'archived' })];
  const none = new Map<string, TaskActivity>();
  assert.equal(archivedCount('r', tasks), 1);
  assert.deepEqual(ids(boardColumns('r', tasks, none, new Map(), false)).done, []);
  assert.deepEqual(ids(boardColumns('r', tasks, none, new Map(), true)).done, ['z']);
  // Merged tasks are done and shown without the switch.
  const merged = task('m', { merged: { at: '', via: 'local', commit: 'c', into: 'main', result: null } });
  assert.deepEqual(ids(boardColumns('r', [...tasks, merged], none, new Map(), false)).done, ['m']);
});

test('a column puts the most recent activity first', () => {
  const old = task('old', { updatedAt: '2026-12-01T00:00:00Z' });
  const ran = task('ran', { updatedAt: '2026-12-01T00:00:00Z', lastRun: { end: 'noChanges', at: '2026-12-15T00:00:00Z', changes: null } });
  const ranBefore = task('ranBefore', { updatedAt: '2026-12-01T00:00:00Z', lastRun: { end: 'noChanges', at: '2026-12-10T00:00:00Z', changes: null } });
  const fresh = task('fresh', { updatedAt: '2026-12-12T00:00:00Z' });
  const seen = task('seen', { updatedAt: '2026-12-01T00:00:00Z' });
  const at = new Map([['seen', Date.parse('2026-12-16T00:00:00Z')]]);
  assert.equal(lastActivity(ran, new Map()), Date.parse('2026-12-15T00:00:00Z'));
  const columns = ids(boardColumns('r', [old, ran, ranBefore, fresh, seen], new Map(), at, false));
  assert.deepEqual(columns.needsYou, ['seen', 'fresh', 'old']);
  assert.deepEqual(columns.done, ['ran', 'ranBefore']);
});

test('the arrow keys move between cards', () => {
  // Columns with 2, 0, 0, 3 and 1 cards.
  const lengths = [2, 0, 0, 3, 1];
  assert.deepEqual(moveFocus(lengths, { col: 0, row: 0 }, 'ArrowDown'), { col: 0, row: 1 });
  assert.deepEqual(moveFocus(lengths, { col: 0, row: 1 }, 'ArrowDown'), { col: 0, row: 1 }, 'stops at the last card');
  assert.deepEqual(moveFocus(lengths, { col: 0, row: 0 }, 'ArrowUp'), { col: 0, row: 0 }, 'stops at the first card');
  // Right skips the empty columns; the row is kept, or the last card of a shorter column.
  assert.deepEqual(moveFocus(lengths, { col: 0, row: 1 }, 'ArrowRight'), { col: 3, row: 1 });
  assert.deepEqual(moveFocus(lengths, { col: 3, row: 2 }, 'ArrowRight'), { col: 4, row: 0 });
  assert.deepEqual(moveFocus(lengths, { col: 4, row: 0 }, 'ArrowRight'), { col: 4, row: 0 }, 'nothing further right');
  assert.deepEqual(moveFocus(lengths, { col: 3, row: 2 }, 'ArrowLeft'), { col: 0, row: 1 });
  assert.deepEqual(moveFocus(lengths, { col: 3, row: 1 }, 'Home'), { col: 3, row: 0 });
  assert.deepEqual(moveFocus(lengths, { col: 3, row: 0 }, 'End'), { col: 3, row: 2 });
  assert.equal(moveFocus(lengths, { col: 0, row: 0 }, 'a'), null, 'other keys are not the board’s');
  assert.equal(moveFocus(lengths, { col: 0, row: 0 }, 'Enter'), null);
});
