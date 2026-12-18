/**
 * The Activity list's model (R6.18): which group each approval, run and code task lands in, the
 * badge's count, the row's action, and what a confidential chat's row leaves out.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import { activityList, needsYouCount, problemText, ROW_STATE, simpleApproval, type ActivityInput } from './activity-model';
import type { ApprovalRequest } from '../core/api';
import type { Agent, CodeTask, ConversationSummary, Task, TaskActivity } from '../core/generated/ipc';

const NOW = Date.parse('2026-12-17T12:00:00Z');
const hoursAgo = (h: number) => new Date(NOW - h * 3_600_000).toISOString();

function chat(id: string, over: Partial<ConversationSummary> = {}): ConversationSummary {
  return { id, title: `Chat ${id}`, archived: false, projectId: null, workdir: null, agentId: null, taskId: null, codeTaskId: null, unread: false, model: null, confidential: false, updatedAt: hoursAgo(1), ...over } as ConversationSummary;
}

const agent = (id: string, over: Partial<Agent> = {}): Agent => ({ id, name: `Agent ${id}`, model: 'anthropic/claude-haiku-5-5', ...over }) as Agent;

function task(id: string, over: Partial<Task> = {}): Task {
  return { id, title: `Task ${id}`, agentId: null, model: null, needsYou: null, lastRun: null, lastConversation: null, lastStatus: null, ...over } as Task;
}

function codeTask(id: string, over: Partial<CodeTask> = {}): CodeTask {
  return { id, title: `Code ${id}`, conversations: [`chat-${id}`], lastRun: null, pr: null, merged: null, ...over } as CodeTask;
}

function approval(id: string, conversation: string | null, over: Partial<ApprovalRequest> = {}): ApprovalRequest {
  return { request_id: id, conversation_id: conversation, connector_id: 'filesystem', tool_name: 'fs_write', input: { path: '/secret/plan.md', content: 'token=abc' }, reason: null, irreversible: false, ...over };
}

function input(over: Partial<ActivityInput> = {}): ActivityInput {
  return { approvals: [], live: new Map(), conversations: [], agents: [], tasks: [], codeTasks: [], approveInline: true, ...over };
}

const live = (startedAt: number, over: { error?: string | null; question?: unknown } = {}) => ({ startedAt, error: null, question: null, ...over });

test('a pending approval of an agent run lands in Needs you, with Approve when it is simple', () => {
  const data = input({ approvals: [approval('approval-1', 'run-1')], conversations: [chat('run-1', { agentId: 'a1' })], agents: [agent('a1', { name: 'Ana' })], live: new Map([['run-1', live(NOW - 60_000)]]) });
  const groups = activityList(data, NOW);
  assert.equal(groups.needsYou.length, 1);
  const row = groups.needsYou[0]!;
  assert.equal(row.kind, 'approval');
  assert.equal(row.source, 'agent');
  assert.equal(row.title, 'Ana');
  assert.equal(row.detail, 'Allow the agent Ana to write a file?');
  assert.equal(row.action, 'approve');
  assert.equal(row.requestId, 'approval-1');
  assert.equal(row.place, 'computer');
  assert.equal(row.model, 'anthropic/claude-haiku-5-5');
  // Listed once: its running turn is not also in Working.
  assert.equal(groups.working.length, 0);
  // No argument reaches the row.
  assert.ok(!JSON.stringify(row).includes('token=abc') && !JSON.stringify(row).includes('/secret/plan.md'));
  assert.equal(needsYouCount(data), 1);
});

test('an irreversible, risky, untrusted or unmarked approval opens its card instead', () => {
  const conversations = [chat('c')];
  const action = (r: ApprovalRequest) => activityList(input({ approvals: [r], conversations }), NOW).needsYou[0]!.action;
  assert.equal(action(approval('1', 'c', { irreversible: true })), 'review');
  assert.equal(action(approval('2', 'c', { reason: { kind: 'risky', sources: [], detail: 'it deletes something' } })), 'review');
  assert.equal(action(approval('3', 'c', { reason: { kind: 'decisor', sources: [], level: 'hard_to_undo' } })), 'review');
  assert.equal(action(approval('4', 'c', { untrusted: { kind: 'web', sources: ['example.com'] } })), 'review');
  // An event from before this change: no mark, the safe side.
  assert.equal(action(approval('5', 'c', { irreversible: undefined })), 'review');
  // Auto's own note does not make a call irreversible.
  assert.equal(action(approval('6', 'c', { reason: { kind: 'auto', sources: [], detail: 'it goes beyond what you asked' } })), 'approve');
});

test('with the setting off, every approval row offers Review', () => {
  const groups = activityList(input({ approvals: [approval('1', 'c')], conversations: [chat('c')], approveInline: false }), NOW);
  assert.equal(groups.needsYou[0]!.action, 'review');
});

test("a confidential chat's row shows neither its title nor the question", () => {
  const groups = activityList(input({ approvals: [approval('1', 'secret')], conversations: [chat('secret', { title: 'Salaries 2027', confidential: true })] }), NOW);
  const row = groups.needsYou[0]!;
  assert.equal(row.title, null);
  assert.equal(row.detail, null);
  assert.equal(row.action, 'review');
  assert.ok(!simpleApproval(approval('1', 'secret'), true));
});

test("a mini app's approvals are not listed", () => {
  assert.equal(needsYouCount(input({ approvals: [approval('1', 'app:calc')] })), 0);
});

test('a paused scheduled run is one row, folded into its approval, and stands alone after a reload', () => {
  const paused = { taskId: 't1', title: 'Daily news', conversationId: 'run-t1', requestId: 'approval-9', tool: 'fs_write', since: hoursAgo(1), until: hoursAgo(-23) };
  const tasks = [task('t1', { title: 'Daily news', agentId: 'a1', needsYou: paused, lastStatus: 'running', lastConversation: 'run-t1' })];
  const conversations = [chat('run-t1', { taskId: 't1', agentId: 'a1' })];
  const both = activityList(input({ approvals: [approval('approval-9', 'run-t1')], tasks, conversations, agents: [agent('a1')] }), NOW);
  assert.equal(both.needsYou.length, 1);
  assert.equal(both.needsYou[0]!.source, 'scheduled');
  assert.equal(both.needsYou[0]!.title, 'Daily news');
  assert.equal(both.working.length, 0, 'its task is not also running');
  // The run's chat is new, and its task still names the previous run's chat: one row all the same.
  const fresh = activityList(input({ approvals: [approval('approval-9', 'run-t1')], tasks: [{ ...tasks[0]!, lastConversation: 'run-before' }], conversations, agents: [agent('a1')] }), NOW);
  assert.deepEqual([fresh.needsYou.length, fresh.working.length], [1, 0]);
  const unpaused = activityList(input({ approvals: [approval('approval-9', 'run-t1')], tasks: [{ ...tasks[0]!, needsYou: null, lastConversation: 'run-before' }], conversations, agents: [agent('a1')] }), NOW);
  assert.deepEqual([unpaused.needsYou.length, unpaused.working.length], [1, 0]);
  const reloaded = activityList(input({ tasks, conversations, agents: [agent('a1')] }), NOW);
  assert.equal(reloaded.needsYou.length, 1);
  assert.equal(reloaded.needsYou[0]!.kind, 'paused');
  assert.equal(reloaded.needsYou[0]!.action, 'review');
});

test('a failed routine run ended Interrupted, read or not; it never waits in Needs you', () => {
  const tasks = [task('t1', { lastStatus: 'failed', lastConversation: 'run-t1', lastRun: hoursAgo(2) })];
  const unread = activityList(input({ tasks, conversations: [chat('run-t1', { taskId: 't1', unread: true })] }), NOW);
  assert.equal(unread.needsYou.length, 0);
  assert.equal(unread.done[0]?.kind, 'failed');
  assert.equal(ROW_STATE[unread.done[0]!.kind], 'interrupted');
  const read = activityList(input({ tasks, conversations: [chat('run-t1', { taskId: 't1', unread: false })] }), NOW);
  assert.equal(read.needsYou.length, 0);
  assert.equal(read.done[0]?.conversationId, 'run-t1');
});

test('running agent runs and code tasks are in Working, with their start and place', () => {
  const groups = activityList(
    input({
      conversations: [chat('run-1', { agentId: 'm' }), chat('plain'), chat('chat-k')],
      agents: [agent('m', { machine: {} as Agent['machine'] })],
      live: new Map([
        ['run-1', live(NOW - 5 * 60_000)],
        ['plain', live(NOW - 60_000)],
        ['chat-k', live(NOW - 120_000)],
      ]),
      codeTasks: [{ task: codeTask('k'), activity: { kind: 'running' } }],
    }),
    NOW
  );
  assert.deepEqual(
    groups.working.map((r) => [r.conversationId, r.source, r.place]),
    [
      ['run-1', 'agent', 'machine'],
      ['chat-k', 'code', 'worktree'],
    ]
  );
  assert.equal(groups.working[0]!.at, NOW - 5 * 60_000);
});

test('a finished scheduled agent run lands in Done with its report link', () => {
  const groups = activityList(
    input({
      tasks: [task('t1', { title: 'Weekly AI news', agentId: 'a1', lastStatus: 'ok', lastConversation: 'run-t1' })],
      conversations: [chat('run-t1', { taskId: 't1', agentId: 'a1', updatedAt: hoursAgo(3) }), chat('run-x', { agentId: 'a1', updatedAt: hoursAgo(1) })],
      agents: [agent('a1')],
    }),
    NOW
  );
  assert.deepEqual(
    groups.done.map((r) => [r.conversationId, r.action]),
    [
      ['run-x', 'open'],
      ['run-t1', 'report'],
    ]
  );
  const report = groups.done[1]!;
  assert.equal(report.taskId, 't1');
  assert.equal(report.agentId, 'a1');
  assert.equal(report.title, 'Weekly AI news');
});

test('code tasks: to review and open PRs in To review, as on the board; a merge is done', () => {
  const pr = { url: 'https://example.com/pr/7', checkedAt: hoursAgo(2), ci: 'passing' } as CodeTask['pr'];
  const merged = { at: hoursAgo(3), via: 'local', commit: 'c', into: 'main', result: null } as CodeTask['merged'];
  const tasks: { task: CodeTask; activity: TaskActivity }[] = [
    { task: codeTask('r', { lastRun: { end: 'changes', at: hoursAgo(1), changes: null } }), activity: { kind: 'toReview' } },
    { task: codeTask('p', { pr }), activity: { kind: 'prOpen', ci: 'passing' } },
    { task: codeTask('f', { pr }), activity: { kind: 'prOpen', ci: 'failing' } },
    { task: codeTask('m', { merged }), activity: { kind: 'merged' } },
    { task: codeTask('x', { lastRun: { end: 'failed', at: hoursAgo(1), changes: null } }), activity: { kind: 'needsYou', reason: 'failed' } },
  ];
  const groups = activityList(input({ codeTasks: tasks }), NOW);
  assert.deepEqual(groups.needsYou, [], 'nothing here waits for an approval or an answer');
  assert.deepEqual(
    groups.toReview.map((r) => [r.codeTaskId, r.action, ROW_STATE[r.kind]]),
    [
      ['r', 'review', 'toReview'],
      ['p', 'pr', 'toReview'],
      ['f', 'pr', 'toReview'],
    ]
  );
  assert.deepEqual(
    groups.done.map((r) => [r.codeTaskId, ROW_STATE[r.kind]]),
    [
      ['x', 'interrupted'],
      ['m', 'done'],
    ]
  );
  assert.equal(needsYouCount(input({ codeTasks: tasks })), 0, 'the badge counts no work to review');
});

test('a code task waiting for approval is in Needs you even before its card reaches the window', () => {
  const tasks: { task: CodeTask; activity: TaskActivity }[] = [
    { task: codeTask('w'), activity: { kind: 'needsYou', reason: 'approval' } },
    { task: codeTask('q'), activity: { kind: 'needsYou', reason: 'question' } },
    { task: codeTask('run'), activity: { kind: 'running' } },
    { task: codeTask('next'), activity: { kind: 'queued', position: 1 } },
  ];
  const groups = activityList(input({ codeTasks: tasks }), NOW);
  assert.deepEqual(
    groups.needsYou.map((r) => [r.codeTaskId, r.kind]),
    [
      ['w', 'approval'],
      ['q', 'question'],
    ]
  );
  assert.deepEqual(
    groups.working.map((r) => [r.codeTaskId, ROW_STATE[r.kind]]),
    [
      ['run', 'working'],
      ['next', 'queued'],
    ]
  );
  assert.equal(needsYouCount(input({ codeTasks: tasks })), 2);
});

test('Done keeps 7 days; older rows wait behind "Show more"; archived chats are left out', () => {
  const groups = activityList(
    input({ conversations: [chat('new', { agentId: 'a', updatedAt: hoursAgo(24) }), chat('old', { agentId: 'a', updatedAt: hoursAgo(24 * 10) }), chat('gone', { agentId: 'a', archived: true })], agents: [agent('a')] }),
    NOW
  );
  assert.deepEqual(
    groups.done.map((r) => r.conversationId),
    ['new']
  );
  assert.deepEqual(
    groups.older.map((r) => r.conversationId),
    ['old']
  );
});

test('the badge counts every row of Needs you once', () => {
  const data = input({
    approvals: [approval('1', 'a'), approval('2', 'chat-k')],
    conversations: [chat('a'), chat('chat-k')],
    codeTasks: [{ task: codeTask('k'), activity: { kind: 'needsYou', reason: 'approval' } }],
    live: new Map([['q', live(NOW, { question: { callId: 'x', question: 'Which?', options: [] } })]]),
  });
  // The code task's approval and its own status are one row; the question is another.
  assert.equal(needsYouCount(data), 3);
});

test('a run whose steps were refused is listed as failed with why, never as finished (U2-09)', () => {
  const runs = [
    { conversationId: 'run-bad', at: hoursAgo(2), status: 'failed' as const, problem: { kind: 'stepsFailed' as const, count: 2 } },
    { conversationId: 'run-ok', at: hoursAgo(3), status: 'ok' as const, problem: null },
  ];
  const data = input({
    conversations: [chat('run-bad', { taskId: 't1', agentId: 'a1' }), chat('run-ok', { taskId: 't1', agentId: 'a1', updatedAt: hoursAgo(3) })],
    agents: [agent('a1')],
    tasks: [task('t1', { agentId: 'a1', runs, lastConversation: 'run-bad', lastStatus: 'failed' })],
  });
  const done = activityList(data, NOW).done;
  const bad = done.find((r) => r.conversationId === 'run-bad')!;
  assert.equal(bad.kind, 'failed');
  assert.deepEqual(bad.problem, { kind: 'stepsFailed', count: 2 });
  assert.equal(problemText(bad.problem!), 'Failed: 2 steps could not run, and the run did not do them another way.');
  assert.equal(bad.action, 'report');
  const ok = done.find((r) => r.conversationId === 'run-ok')!;
  assert.equal(ok.kind, 'finished');
  assert.equal(ok.problem, null);
  // Unread, the failure is listed with the same reason, as Interrupted, not as waiting for the person.
  const unread = input({ ...data, conversations: [chat('run-bad', { taskId: 't1', agentId: 'a1', unread: true })] });
  const listed = activityList(unread, NOW);
  assert.equal(listed.needsYou.length, 0);
  const ended = listed.done.find((r) => r.conversationId === 'run-bad')!;
  assert.equal(ended.kind, 'failed');
  assert.deepEqual(ended.problem, { kind: 'stepsFailed', count: 2 });
});

test('a run that ended before its turn, or under a closed app, reads as failed, never as working (R6.23)', () => {
  // Stopped before it had a chat: its task's own row, under Ended, that opens the task.
  const early = activityList(
    input({ tasks: [task('t1', { title: 'Sol Diário', lastStatus: 'failed', lastConversation: '', lastRun: hoursAgo(1), runs: [{ conversationId: '', at: hoursAgo(1), status: 'failed', problem: { kind: 'notStarted' } }] })] }),
    NOW
  );
  assert.equal(early.working.length, 0);
  const row = early.done[0]!;
  assert.deepEqual([row.kind, row.source, row.title, row.taskId, row.conversationId], ['failed', 'scheduled', 'Sol Diário', 't1', null]);
  assert.equal(problemText(row.problem!), 'Failed: it could not start. Try running it again.');
  // Closed at the next start: its chat's row is failed with why.
  const closed = activityList(
    input({
      conversations: [chat('run-1', { taskId: 't1' })],
      tasks: [task('t1', { lastStatus: 'failed', lastConversation: 'run-1', runs: [{ conversationId: 'run-1', at: hoursAgo(1), status: 'failed', problem: { kind: 'interrupted' } }] })],
    }),
    NOW
  );
  assert.equal(closed.working.length, 0);
  assert.equal(closed.done[0]!.kind, 'failed');
  assert.equal(problemText(closed.done[0]!.problem!), 'Failed: the app closed while it ran.');
});

test('a scheduled run still going without a chat is the task’s, not a plain chat', () => {
  const groups = activityList(input({ tasks: [task('t1', { lastStatus: 'running', lastConversation: '', lastRun: hoursAgo(1) })] }), NOW);
  assert.equal(groups.working[0]!.source, 'scheduled');
});
