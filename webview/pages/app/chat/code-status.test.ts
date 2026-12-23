/**
 * The Código sidebar's model: tasks grouped by repository with the Code chats that have no task,
 * each task's status from what the backend sent (or the task's own record before that), and the
 * badge a status event turns into.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import { shortDate } from '../core/locale';
import { activityOf, applyTaskStatus, badge, commitReceipt, groupCodeList, mergeDetail, startsWaiting, waitingNotice } from './code-status';
import type { CodeTask, Repo, TaskActivity, TaskPr } from '../core/generated/ipc';
import { UNVERIFIED } from '../core/work-state';
import { approvalNow, composerDestination, modeOf, navigate, openCreatedTask, state } from '../core/state';

// `changed()` redraws on the next frame; there is no frame here.
(globalThis as { requestAnimationFrame?: (f: () => void) => number }).requestAnimationFrame = () => 0;

const repo = (id: string, name = id): Repo => ({ id, path: `/src/${name}`, name, defaultBranch: 'main', remote: null, addedAt: '2026-12-01T00:00:00Z', approvedConfig: null, skipDependencies: false, check: null });

function task(id: string, repoId: string, over: Partial<CodeTask> = {}): CodeTask {
  return {
    id,
    repoId,
    title: `Task ${id}`,
    branch: `cortex/${id}`,
    baseBranch: 'main',
    baseCommit: 'abc',
    worktree: `/wt/${id}`,
    state: 'active',
    conversations: [`chat-${id}`],
    snapshot: null,
    lastRun: null,
    environment: { config: null, configHash: null, problem: null, ports: [], hidden: [], files: null, setup: 'none', seeded: [], check: null },
    check: null,
    pr: null,
    merged: null,
    closed: false,
    agent: null,
    agentSessions: [],
    agentUsage: { runs: 0, unmeasured: 0, tokens: null, costs: [] },
    createdAt: `2026-12-1${id.length}T00:00:00Z`,
    updatedAt: '2026-12-16T00:00:00Z',
    ...over,
  };
}

test('a queued task receives the first send before the composer and summaries catch up', () => {
  const created = task('queued', 'r1');
  state.taskStatus.set(created.id, { kind: 'queued', position: 1 });
  assert.equal(composerDestination(null), null);
  openCreatedTask(created);
  assert.equal(composerDestination(null), 'chat-queued');
  assert.equal(composerDestination('previous'), 'chat-queued');
  assert.equal(approvalNow(composerDestination(null)), modeOf('chat-queued'));
  navigate({ kind: 'home' });
  state.codeTasks = [];
  state.taskStatus.delete(created.id);
});

const chat = (id: string, over: Partial<{ archived: boolean; projectId: string | null; agentId: string | null; workdir: string | null; codeTaskId: string | null }> = {}) => ({
  id,
  archived: false,
  projectId: null,
  agentId: null,
  workdir: '/src/app',
  codeTaskId: null,
  ...over,
});

test('tasks are grouped by repository, active and archived apart, newest first', () => {
  const repos = [repo('r1', 'app'), repo('r2', 'site')];
  const tasks = [task('a', 'r1', { createdAt: '2026-12-10T00:00:00Z' }), task('b', 'r1', { createdAt: '2026-12-12T00:00:00Z' }), task('c', 'r1', { state: 'archived' }), task('d', 'r2')];
  const { groups } = groupCodeList(repos, tasks, []);
  assert.deepEqual(
    groups.map((g) => [g.repo.name, g.active.map((t) => t.id), g.archived.map((t) => t.id)]),
    [
      ['app', ['b', 'a'], ['c']],
      ['site', ['d'], []],
    ]
  );
});

test('Code chats with no known task are listed under no repository', () => {
  const repos = [repo('r1')];
  const tasks = [task('a', 'r1'), task('orphan', 'gone')];
  const chats = [
    chat('chat-a', { codeTaskId: 'a' }), // a task's own chat: under its task
    chat('main-checkout'), // a Code chat with no task
    chat('of-removed-repo', { codeTaskId: 'orphan' }), // its repository is no longer listed
    chat('of-unknown', { codeTaskId: 'nope' }),
    chat('plain', { workdir: null }), // not a Code chat
    chat('archived', { archived: true }),
    chat('in-project', { projectId: 'p' }),
    chat('agent-run', { agentId: 'g' }),
  ];
  assert.deepEqual(
    groupCodeList(repos, tasks, chats).loose.map((c) => c.id),
    ['main-checkout', 'of-removed-repo', 'of-unknown']
  );
});

test('a status comes from the backend, else from the task record', () => {
  const statuses = new Map<string, TaskActivity>();
  assert.deepEqual(activityOf(task('a', 'r'), statuses), { kind: 'idle' });
  // Edits with no test run stay To review, with a note; failed tests need you.
  const untested = task('a', 'r', { lastRun: { end: 'changes', at: '', changes: null, unverified: 'noTest' } });
  assert.deepEqual(badge(activityOf(untested, statuses), untested), { label: 'To review', title: 'No test was run.', tone: 'review' });
  // So does a doubt about the test run.
  for (const reason of ['testsChanged', 'checkIncomplete'] as const) {
    const noted = task('a', 'r', { lastRun: { end: 'changes', at: '', changes: null, unverified: reason } });
    assert.deepEqual(badge(activityOf(noted, statuses), noted), { label: 'To review', title: UNVERIFIED[reason], tone: 'review' });
  }
  const failing = task('a', 'r', { lastRun: { end: 'changes', at: '', changes: null, unverified: 'testsFailed' } });
  assert.deepEqual(badge(activityOf(failing, statuses), failing), { label: 'Needs you', title: 'The tests failed.', tone: 'needs' });
  assert.deepEqual(activityOf(task('a', 'r', { lastRun: { end: 'changes', at: '', changes: null } }), statuses), { kind: 'toReview' });
  assert.deepEqual(activityOf(task('a', 'r', { lastRun: { end: 'failed', at: '', changes: null } }), statuses), { kind: 'needsYou', reason: 'failed' });
  assert.deepEqual(activityOf(task('a', 'r', { state: 'archived', lastRun: { end: 'changes', at: '', changes: null } }), statuses), { kind: 'archived' });
  statuses.set('a', { kind: 'running' });
  assert.deepEqual(activityOf(task('a', 'r', { lastRun: { end: 'changes', at: '', changes: null } }), statuses), { kind: 'running' });
});

test('each status has its badge, in the shared vocabulary', () => {
  const ran = { lastRun: { end: 'noChanges', at: '', changes: null } } as const;
  const cases: [TaskActivity, string, string, { lastRun: CodeTask['lastRun'] }?][] = [
    [{ kind: 'queued', position: 2 }, 'Queued · 2', 'queued'],
    [{ kind: 'running' }, 'Working', 'running'],
    [{ kind: 'needsYou', reason: 'approval' }, 'Needs you', 'needs'],
    [{ kind: 'needsYou', reason: 'question' }, 'Needs you', 'needs'],
    [{ kind: 'needsYou', reason: 'failed' }, 'Interrupted', 'needs'],
    [{ kind: 'toReview' }, 'To review', 'review'],
    // A task that never ran says so in one word, wherever it is listed.
    [{ kind: 'idle' }, 'Not started', 'queued'],
    [{ kind: 'idle' }, 'Completed', 'merged', ran],
    [{ kind: 'archived' }, 'Archived task', 'idle'],
  ];
  for (const [activity, label, tone, over] of cases) {
    const b = badge(activity, over);
    assert.equal(b.label, label, JSON.stringify(activity));
    assert.equal(b.tone, tone);
    assert.ok(b.title.length > 10);
  }
  assert.match(badge({ kind: 'needsYou', reason: 'failed' }).title, /failed/);
  // The queue says why it waits, with the limit and where to change it.
  assert.match(badge({ kind: 'queued', position: 2 }, undefined, 3).title, /Number 2 in the queue.*at most 3 at a time.*Settings/);
  assert.match(badge({ kind: 'idle' }).title, /Not started yet/);
});

test('a task starts waiting once, for an approval or an answer, never for a failure', () => {
  assert.equal(startsWaiting({ kind: 'running' }, { kind: 'needsYou', reason: 'approval' }), true);
  assert.equal(startsWaiting(undefined, { kind: 'needsYou', reason: 'question' }), true);
  assert.equal(startsWaiting({ kind: 'needsYou', reason: 'approval' }, { kind: 'needsYou', reason: 'approval' }), false, 'a second card is not news');
  assert.equal(startsWaiting({ kind: 'needsYou', reason: 'approval' }, { kind: 'needsYou', reason: 'question' }), true);
  assert.equal(startsWaiting({ kind: 'running' }, { kind: 'needsYou', reason: 'failed' }), false);
  assert.equal(startsWaiting({ kind: 'needsYou', reason: 'approval' }, { kind: 'running' }), false);
  assert.match(waitingNotice('Fix the tests', 'approval'), /“Fix the tests” needs you: .*approval/);
  assert.match(waitingNotice('Fix the tests', 'question'), /answer/);
});

test('a status event changes the task badge, and an unknown task asks for a reload', () => {
  state.codeTasks = [task('a', 'r1')];
  state.taskStatus = new Map();
  const label = () => badge(activityOf(state.codeTasks[0]!, state.taskStatus), state.codeTasks[0]!).label;
  assert.equal(label(), 'Not started');
  assert.equal(applyTaskStatus({ taskId: 'a', activity: { kind: 'queued', position: 1 }, lastRun: null }), false);
  assert.equal(label(), 'Queued · 1');
  applyTaskStatus({ taskId: 'a', activity: { kind: 'running' }, lastRun: null });
  assert.equal(label(), 'Working');
  applyTaskStatus({ taskId: 'a', activity: { kind: 'needsYou', reason: 'approval' }, lastRun: null });
  assert.equal(label(), 'Needs you');
  applyTaskStatus({ taskId: 'a', activity: { kind: 'toReview' }, lastRun: null });
  assert.equal(label(), 'To review');
  state.codeTasks[0]!.closed = true;
  assert.equal(applyTaskStatus({ taskId: 'a', activity: { kind: 'toReview' }, lastRun: null }), true, 'reload a reopened task');
  assert.equal(applyTaskStatus({ taskId: 'new', activity: { kind: 'running' }, lastRun: null }), true);
});

test('a merge shows its local date and seven characters of the task commit', () => {
  const at = '2026-12-19T13:00:00Z';
  assert.equal(mergeDetail({ at, via: 'elsewhere', commit: 'abcdef123456', into: 'main', result: null }), `${shortDate(at)} · abcdef1`);
});

test('pull requests, merges and orphans have their badges, from events or the record', () => {
  const cases: [TaskActivity, string, string][] = [
    [{ kind: 'prOpen', ci: 'none' }, 'PR open', 'pr'],
    [{ kind: 'prOpen', ci: 'running' }, 'CI running', 'queued'],
    [{ kind: 'prOpen', ci: 'failing' }, 'CI failing', 'needs'],
    [{ kind: 'prOpen', ci: 'passing' }, 'CI passed', 'review'],
    [{ kind: 'merged' }, 'Merged', 'merged'],
    [{ kind: 'closed' }, 'Closed task', 'idle'],
    [{ kind: 'orphan' }, 'Interrupted', 'needs'],
  ];
  for (const [activity, label, tone] of cases) assert.deepEqual([badge(activity).label, badge(activity).tone], [label, tone]);
  const none = new Map<string, TaskActivity>();
  const pr: TaskPr = { forge: 'github', number: 4, url: '', title: '', state: 'open', checks: [], ci: 'failing', head: null, checkedAt: '' };
  const changes = { lastRun: { end: 'changes', at: '', changes: null } } as const;
  // An open PR says more than "to review"; a failed run says more than the PR.
  assert.deepEqual(activityOf(task('a', 'r', { ...changes, pr }), none), { kind: 'prOpen', ci: 'failing' });
  assert.deepEqual(activityOf(task('a', 'r', { lastRun: { end: 'failed', at: '', changes: null }, pr }), none), { kind: 'needsYou', reason: 'failed' });
  assert.deepEqual(activityOf(task('a', 'r', { ...changes, pr: { ...pr, state: 'closed' } }), none), { kind: 'toReview' });
  const merged = { at: '', via: 'local', commit: 'c', into: 'main', result: null } as const;
  assert.deepEqual(activityOf(task('a', 'r', { pr, merged }), none), { kind: 'merged' });
  assert.deepEqual(activityOf(task('a', 'r', { state: 'orphan', merged }), none), { kind: 'merged' });
  assert.deepEqual(activityOf(task('a', 'r', { ...changes, closed: true }), none), { kind: 'closed' });
  // An orphan is listed with the active tasks: it needs the user.
  assert.deepEqual(
    groupCodeList([repo('r')], [task('o', 'r', { state: 'orphan' })], []).groups[0]!.active.map((t) => t.id),
    ['o']
  );
  // Its record changed with these statuses: the caller reloads the tasks.
  state.codeTasks = [task('a', 'r1')];
  assert.equal(applyTaskStatus({ taskId: 'a', activity: { kind: 'prOpen', ci: 'running' }, lastRun: null }), true);
  assert.equal(applyTaskStatus({ taskId: 'a', activity: { kind: 'running' }, lastRun: null }), false);
});

test('a commit on a task without a PR suggests Branch and preserves the whole subject', () => {
  assert.deepEqual(commitReceipt('53da37c fix: guardar <texto> e espaços', { pr: null }), { summary: '53da37c: fix: guardar <texto> e espaços', suggestBranch: true });
});

test('an existing PR or a checkout without a task needs no Branch suggestion', () => {
  const pr: TaskPr = { forge: 'github', number: 4, url: '', title: '', state: 'open', checks: [], ci: 'failing', head: null, checkedAt: '' };
  for (const context of [{ pr }, null]) {
    assert.deepEqual(commitReceipt('123456789abc Count the notes', context), { summary: '123456789abc: Count the notes', suggestBranch: false });
  }
});

test('a limit wins over changes and the badge explains what to do', () => {
  for (const limit of ['cost', 'time', 'steps', 'monthly'] as const) {
    const t = task('a', 'repo', { lastRun: { end: 'changes', limit, changes: null, at: '' } });
    const activity = activityOf(t, new Map());
    assert.deepEqual(activity, { kind: 'needsYou', reason: 'limit' });
    const b = badge(activity, t);
    assert.equal(b.label, 'Needs you');
    assert.equal(b.title.includes('Continue'), limit !== 'monthly');
    assert.ok(b.title.toLowerCase().includes(limit === 'steps' ? 'step' : limit));
  }
});
