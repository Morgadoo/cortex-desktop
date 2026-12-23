/**
 * The Activity list's model (R6.18): which group each approval, run and code task lands in, the
 * badge's count, the row's action, and what a confidential chat's row leaves out.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import { activityList, needsYouCount, newOutsideApprovals, outsideWorking, problemText, ROW_STATE, simpleApproval, type ActivityInput } from './activity-model';
import type { ApprovalRequest } from '../core/api';
import type { Agent, CodeTask, ConversationSummary, LastRun, LiveRun, Task, TaskActivity } from '../core/generated/ipc';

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

test('ending a run moves it once into time order and refreshes related records', () => {
  const conversations = [chat('old', { agentId: 'a', updatedAt: hoursAgo(2) }), chat('new', { taskId: 't' }), chat('first', { agentId: 'a', updatedAt: hoursAgo(0) })];
  const data = input({ conversations, agents: [agent('a')], tasks: [task('t')], live: new Map([['new', live(NOW)]]) });
  const before = activityList(data, NOW);
  assert.equal(before.working[0]?.conversationId, 'new');
  assert.equal(before.done.length, 2);
  const after = activityList({ ...data, live: new Map(), tasks: [task('t', { title: 'Updated' })] }, NOW);
  assert.equal(after.working.length, 0);
  assert.deepEqual(
    after.done.map((row) => row.conversationId),
    ['first', 'new', 'old']
  );
  assert.equal(after.done[1]?.title, 'Updated');
  assert.equal(after.done[2]?.key, before.done[1]?.key);
});

test('a stopped code task needs a decision about a limit', () => {
  const groups = activityList(input({ codeTasks: [{ task: codeTask('k'), activity: { kind: 'needsYou', reason: 'limit' } }] }), NOW);
  assert.equal(groups.needsYou[0]?.kind, 'limit');
  assert.equal(groups.needsYou[0]?.action, 'open');
  assert.equal(groups.needsYou[0]?.detail, 'Turn limit reached');
});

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
  // What the reviewer model doubts is looked at on its card, not answered from the row.
  assert.equal(action(approval('6', 'c', { reason: { kind: 'risky', sources: [], detail: 'the reviewer model you chose wants you to look at it' } })), 'review');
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

test('a routine run from "Run now" that failed is dated by its own end, not by its schedule', () => {
  const runs = [{ conversationId: 'run-t1', at: hoursAgo(1), status: 'failed' as const, problem: { kind: 'noAnswer' as const } }];
  const tasks = [task('t1', { lastStatus: 'failed', lastConversation: 'run-t1', lastRun: hoursAgo(24 * 9), runs })];
  const conversations = [chat('run-t1', { taskId: 't1', unread: true })];
  const { done, older } = activityList(input({ tasks, conversations }), NOW);
  assert.deepEqual([done.map((r) => r.conversationId), older.length], [['run-t1'], 0]);
});

test('a routine that sent by itself waits for a choice, once, and goes with the answer', () => {
  const t = task('t1', { title: 'Daily news', agentId: 'a1', needsChoice: true });
  const waiting = input({ tasks: [t], agents: [agent('a1')] });
  const [row, ...others] = activityList(waiting, NOW).needsYou;
  assert.deepEqual([row?.kind, row?.action, row?.title, row?.taskId, others.length], ['choice', 'choose', 'Daily news', 't1', 0]);
  assert.equal(needsYouCount(waiting), 1);
  assert.equal(needsYouCount(input({ tasks: [{ ...t, needsChoice: false }] })), 0);
  // Its run goes on meanwhile.
  const running = activityList(input({ tasks: [{ ...t, lastStatus: 'running' }], agents: [agent('a1')] }), NOW);
  assert.deepEqual([running.needsYou.length, running.working.length], [1, 1]);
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

test('failed routine rows keep the durable invocation on interrupted and done paths', () => {
  const failedRun = (conversationId: string, runId: string) => ({ conversationId, at: hoursAgo(1), status: 'failed' as const, problem: { kind: 'interrupted' as const }, runId });
  const read = activityList(
    input({
      tasks: [task('t1', { lastStatus: 'failed', lastConversation: 'read-run', runs: [failedRun('read-run', 'routine-read')] })],
      conversations: [chat('read-run', { taskId: 't1' })],
    }),
    NOW
  );
  assert.equal(read.done[0]?.routineRunId, 'routine-read');

  const unread = activityList(
    input({
      tasks: [task('t1', { lastStatus: 'failed', lastConversation: 'unread-run', runs: [failedRun('unread-run', 'routine-unread')] })],
      conversations: [chat('unread-run', { taskId: 't1', unread: true })],
    }),
    NOW
  );
  assert.equal(unread.done[0]?.routineRunId, 'routine-unread');

  const early = activityList(input({ tasks: [task('t1', { lastStatus: 'failed', lastConversation: '', runs: [failedRun('', 'routine-early')] })] }), NOW);
  assert.equal(early.done[0]?.routineRunId, 'routine-early');
  assert.match(early.done[0]!.key, /routine-early/);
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

test('a run whose model does not answer says so while it is asked again', () => {
  const turn = (retry: { reason: 'unreachable' } | null) => new Map([['run-1', { ...live(NOW), retry }]]);
  const working = (retry: { reason: 'unreachable' } | null) => activityList(input({ conversations: [chat('run-1', { agentId: 'm' })], agents: [agent('m')], live: turn(retry) }), NOW).working[0]!;
  assert.equal(working({ reason: 'unreachable' }).detail, 'The model’s service isn’t answering.');
  assert.equal(working(null).detail, null);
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

test('a finished routine keeps its durable invocation separate from a live run', () => {
  const groups = activityList(
    input({
      tasks: [task('t1', { lastStatus: 'ok', lastConversation: 'run-t1', runs: [{ conversationId: 'run-t1', at: hoursAgo(1), status: 'ok', problem: null, runId: 'routine-1' }] })],
      conversations: [chat('run-t1', { taskId: 't1', updatedAt: hoursAgo(1) })],
      liveRuns: [outside('live-1', { origin: 'routine', kind: 'routine' })],
    }),
    NOW
  );
  const routine = groups.done.find((r) => r.conversationId === 'run-t1')!;
  const liveRun = groups.working.find((r) => r.runId === 'live-1')!;
  assert.equal(routine.source, 'scheduled');
  assert.equal(routine.routineRunId, 'routine-1');
  assert.equal(routine.runId, null);
  assert.equal(liveRun.runId, 'live-1');
  assert.equal(liveRun.routineRunId, null);
  assert.notEqual(routine.routineRunId, liveRun.runId);
  assert.match(routine.key, /routine-1/);
});

test('after a restart, a routine run the registry still holds is one row, the one with its report', () => {
  const ended = { origin: 'routine', kind: 'routine', conversationId: 'run-t1', state: 'done', endedAt: hoursAgo(1) } as const;
  const groups = activityList(
    input({
      agents: [agent('a')],
      tasks: [task('t1', { agentId: 'a', lastStatus: 'ok', lastConversation: 'run-t1', runs: [{ conversationId: 'run-t1', at: hoursAgo(1), status: 'ok', problem: null, runId: 'routine-1' }] })],
      conversations: [chat('run-t1', { taskId: 't1', agentId: 'a', updatedAt: hoursAgo(1) }), chat('forgotten', { taskId: 't1', archived: true, updatedAt: hoursAgo(1) })],
      liveRuns: [
        outside('before', ended),
        // Nothing else says how these two ended, so their own rows stay.
        outside('elsewhere', { ...ended, conversationId: 'not-here' }),
        outside('lost', { ...ended, conversationId: 'forgotten', state: 'running', endedAt: null, interrupted: true }),
      ],
    }),
    NOW
  );
  assert.deepEqual(groups.done.map((r) => `${r.runId ?? r.conversationId} ${r.kind} ${r.action}`).sort(), ['elsewhere finished open', 'lost failed open', 'run-t1 finished report']);
});

test('legacy routine results and ordinary rows have no durable routine ID', () => {
  const groups = activityList(
    input({
      approvals: [approval('approval-chat', 'plain-chat')],
      conversations: [chat('legacy-run', { taskId: 'legacy', agentId: 'a', updatedAt: hoursAgo(1) }), chat('agent-run', { agentId: 'a' }), chat('plain-chat')],
      agents: [agent('a')],
      tasks: [task('legacy', { lastStatus: 'ok', lastConversation: 'legacy-run', runs: [{ conversationId: 'legacy-run', at: hoursAgo(1), status: 'ok', problem: null }] })],
      codeTasks: [{ task: codeTask('code', { lastRun: { end: 'changes', at: hoursAgo(1), changes: null } }), activity: { kind: 'toReview' } }],
      liveRuns: [outside('outside-1')],
    }),
    NOW
  );
  const legacy = groups.done.find((r) => r.conversationId === 'legacy-run')!;
  assert.equal(legacy.routineRunId, null);
  assert.equal(legacy.action, 'report');
  assert.equal(legacy.conversationId, 'legacy-run', 'the original conversation remains directly accessible');
  assert.equal(legacy.key, 'finished:legacy-run');
  assert.equal(groups.done.find((r) => r.conversationId === 'agent-run')?.routineRunId, null);
  assert.equal(groups.needsYou.find((r) => r.conversationId === 'plain-chat')?.routineRunId, null);
  assert.equal(groups.toReview.find((r) => r.codeTaskId === 'code')?.routineRunId, null);
  assert.equal(groups.working.find((r) => r.runId === 'outside-1')?.routineRunId, null);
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

test('a routine says what it did not do because nobody could approve it, failed or not', () => {
  const left = (step: 'publish' | 'changes', failed: boolean) => ({ kind: 'leftOut' as const, step, failed });
  const runs = [
    { conversationId: 'pushed', at: hoursAgo(2), status: 'failed' as const, problem: left('publish', true) },
    { conversationId: 'around', at: hoursAgo(3), status: 'ok' as const, problem: left('changes', false) },
  ];
  const conversations = runs.map((r) => chat(r.conversationId, { taskId: 't1', updatedAt: r.at }));
  const done = activityList(input({ conversations, tasks: [task('t1', { runs })] }), NOW).done;
  const said = done.map((r) => [r.kind, problemText(r.problem!)]);
  assert.deepEqual(said, [
    ['failed', 'It did not publish your work: a routine may not do that by itself. Choose “Pause and notify me” in the routine to approve it while it runs.'],
    ['finished', 'It did not change files or run a command: this routine may not make changes. Turn on “Allow changes” in the routine to let it.'],
  ]);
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

/** A run started outside the window, as the live-run registry lists it (R6.25). */
function outside(id: string, over: Partial<LiveRun> = {}): LiveRun {
  const at = new Date(NOW - 60_000).toISOString();
  return {
    formatVersion: 1,
    id,
    kind: 'headless',
    origin: 'terminal',
    tool: 'cortex',
    title: `Run ${id}`,
    model: 'openai/test-model',
    workspace: null,
    conversationId: `headless-${id}`,
    state: 'running',
    step: null,
    waiting: null,
    cost: { usd: 0, known: false },
    tokens: { input: 0, output: 0, cached: 0 },
    startedAt: at,
    heartbeatAt: new Date(NOW - 2_000).toISOString(),
    endedAt: null,
    pid: 4242,
    pidStartedAt: null,
    transcript: { events: 'events.jsonl', conversation: null, external: null },
    control: false,
    interrupted: false,
    ...over,
  };
}

const stopped = outside('attempt', { origin: 'app', kind: 'chat', state: 'stopped', conversationId: 'second', endedAt: hoursAgo(1), title: 'Code k' });

function limited(over: Partial<LastRun> = {}): ActivityInput['codeTasks'][number] {
  const lastRun: LastRun = { end: 'noChanges', at: hoursAgo(1), changes: null, limit: 'cost', conversationId: 'second', runId: 'attempt', ...over };
  return { task: codeTask('k', { conversations: ['first', 'second'], lastRun }), activity: { kind: 'needsYou', reason: 'limit' } };
}

test('a stopped window attempt appears once after restart and opens the task chat that hit the limit', () => {
  for (const kind of ['chat', 'code'] as const) {
    const data = input({ codeTasks: [limited()], liveRuns: [{ ...stopped, kind, title: 'Different registry title' }] });
    const groups = activityList(data, NOW);
    assert.deepEqual([groups.needsYou.length, groups.working, groups.toReview, groups.done, groups.older], [1, [], [], [], []]);
    const row = groups.needsYou[0]!;
    assert.deepEqual([row.kind, row.source, row.codeTaskId, row.action, row.conversationId, row.runId], ['limit', 'code', 'k', 'open', 'second', null]);
    assert.equal(row.detail, 'Stopped at its cost limit; Continue resumes.');
    assert.equal(needsYouCount(data), 1);
  }
});

test('matching titles or conversations never suppress other attempts, including an older stop after Continue', () => {
  const liveRuns = [stopped, { ...stopped, id: 'previous', state: 'done' as const }, { ...stopped, id: 'earlier' }, outside('terminal', { title: stopped.title, state: 'done', endedAt: hoursAgo(2) })];
  const data = input({ codeTasks: [limited()], liveRuns });
  assert.deepEqual(
    activityList(data, NOW).done.map((row) => [row.runId, row.kind, row.note]),
    [
      ['previous', 'finished', null],
      ['earlier', 'failed', 'stopped'],
      ['terminal', 'finished', null],
    ]
  );
  const next = activityList({ ...data, codeTasks: [limited({ runId: 'next' })] }, NOW);
  assert.equal(next.done.find((r) => r.runId === 'attempt')?.note, 'stopped');
});

test('only an exact stopped app attempt matches, with both IDs present and the chat still in the task', () => {
  for (const run of [
    { ...stopped, origin: 'terminal' as const },
    { ...stopped, conversationId: 'first' },
    { ...stopped, conversationId: null },
    { ...stopped, state: 'done' as const },
    { ...stopped, state: 'failed' as const },
    { ...stopped, state: 'running' as const },
  ]) {
    const groups = activityList(input({ codeTasks: [limited()], liveRuns: [run] }), NOW);
    assert.equal(groups.working.length + groups.done.length, 1);
  }
  for (const last of [{ runId: undefined }, { conversationId: undefined }, { runId: '' }, { conversationId: 'unrelated' }]) {
    const data = input({ codeTasks: [limited(last)], liveRuns: [{ ...stopped, conversationId: last.conversationId || 'second' }] });
    const groups = activityList(data, NOW);
    assert.equal(groups.done[0]?.runId, stopped.id);
    assert.equal(groups.needsYou[0]?.conversationId, 'runId' in last ? 'second' : 'first');
  }
});

test('a terminal approval stays actionable beside a limit; an active task approval takes priority over its last stop', () => {
  const terminal = outside('terminal', { title: stopped.title, conversationId: 'second', state: 'waiting', control: true, waiting: { requestId: 'a'.repeat(32), action: 'edit' } });
  const data = input({ codeTasks: [limited()], liveRuns: [stopped, terminal] });
  assert.deepEqual(
    activityList(data, NOW).needsYou.map((r) => r.kind),
    ['limit', 'approval']
  );
  assert.equal(needsYouCount(data), 2);
  assert.equal(needsYouCount({ ...data, approveOutside: false }), 1);
  const active = activityList({ ...data, approvals: [approval('request', 'second')] }, NOW);
  assert.deepEqual(
    active.needsYou.map((r) => r.kind),
    ['approval', 'approval']
  );
  assert.equal(active.needsYou[0]?.requestId, 'request');
  assert.equal(active.needsYou[1]?.runId, 'terminal');
  assert.equal(active.done[0]?.note, 'stopped');
});

test('a confidential task exposes only the shared reason and keeps an earlier app attempt anonymous', () => {
  const data = input({
    codeTasks: [limited({ limit: 'monthly' })],
    conversations: [chat('first'), chat('second', { confidential: true, title: 'Private chat' })],
    liveRuns: [stopped, { ...stopped, id: 'previous', title: 'Private history' }],
  });
  const groups = activityList(data, NOW);
  assert.equal(groups.needsYou[0]?.title, null);
  assert.equal(groups.needsYou[0]?.detail, "Monthly budget reached. Raise it on the agent's page.");
  assert.equal(groups.done[0]?.title, null);
  assert.ok(!/Private|Code k/.test(JSON.stringify(groups)));
  assert.equal(data.liveRuns?.[1]?.title, 'Private history');
});

test('a run started in the terminal works beside the window’s own runs, and opens read-only', () => {
  const groups = activityList(
    input({
      conversations: [chat('run-1', { agentId: 'm' })],
      agents: [agent('m')],
      live: new Map([['run-1', live(NOW - 5 * 60_000)]]),
      liveRuns: [outside('t1')],
    }),
    NOW
  );
  assert.deepEqual(
    groups.working.map((r) => [r.source, r.runId, r.conversationId]),
    [
      ['agent', null, 'run-1'],
      ['terminal', 't1', null],
    ]
  );
  const row = groups.working[1]!;
  assert.equal(row.title, 'Run t1');
  assert.equal(row.model, 'openai/test-model');
  assert.equal(row.place, 'computer');
  assert.equal(row.action, 'open');
  assert.equal(row.note, null);
  assert.equal(row.at, NOW - 60_000);
  assert.equal(outsideWorking([outside('t1'), outside('t2', { state: 'done' })], NOW), 1);
});

test('an outside run that ended is in Ended; a stopped, silent or interrupted one says so', () => {
  const ended = new Date(NOW - 3_600_000).toISOString();
  const groups = activityList(
    input({
      liveRuns: [
        outside('done', { state: 'done', endedAt: ended }),
        outside('stopped', { state: 'stopped', endedAt: ended }),
        outside('gone', { state: 'failed', interrupted: true, endedAt: ended }),
        outside('quiet', { heartbeatAt: new Date(NOW - 45_000).toISOString() }),
        outside('nightly', { origin: 'routine', kind: 'routine' }),
      ],
    }),
    NOW
  );
  assert.deepEqual(
    groups.working.map((r) => [r.runId, r.source, r.note]),
    [
      ['quiet', 'terminal', 'noSignal'],
      ['nightly', 'scheduled', null],
    ]
  );
  const done = new Map(groups.done.map((r) => [r.runId, [ROW_STATE[r.kind], r.note, r.at]]));
  assert.deepEqual(done.get('done'), ['done', null, NOW - 3_600_000]);
  // Stopped before the end is Interrupted, as for the window's own work.
  assert.deepEqual(done.get('stopped'), ['interrupted', 'stopped', NOW - 3_600_000]);
  assert.deepEqual(done.get('gone'), ['interrupted', 'interrupted', NOW - 3_600_000]);
  assert.deepEqual(
    groups.working.map((r) => ROW_STATE[r.kind]),
    ['working', 'working']
  );
  // Following is all the window does: nothing here waits for the person.
  assert.equal(groups.needsYou.length, 0);
});

test('only an active controllable terminal card needs attention and opens its own run', () => {
  const waiting = { requestId: 'a'.repeat(32), action: 'edit' };
  const run = outside('live', { control: true, state: 'waiting', waiting });
  const data = input({ liveRuns: [run, { ...run, id: 'closed', interrupted: true }, { ...run, id: 'old', control: false }, { ...run, id: 'bad', waiting: {} }] });
  assert.deepEqual(
    activityList(data, NOW).needsYou.map((row) => [row.runId, row.action]),
    [['live', 'open']]
  );
  assert.equal(needsYouCount(data), 1);
  assert.equal(needsYouCount({ ...data, approveOutside: false }), 0);
  assert.equal(activityList({ ...data, approveOutside: false }, NOW).needsYou.length, 0);
  const notified = new Set<string>();
  assert.deepEqual(newOutsideApprovals(data.liveRuns!, notified), [waiting.requestId]);
  assert.deepEqual(newOutsideApprovals([{ ...run, heartbeatAt: new Date(NOW).toISOString() }], notified), []);
  const second = { ...waiting, requestId: 'b'.repeat(32) };
  assert.deepEqual(newOutsideApprovals([{ ...run, waiting: second }], notified), [second.requestId]);
});

test('a confidential run lends no title, and without the list nothing is added', () => {
  const groups = activityList(input({ liveRuns: [outside('c', { title: '' })] }), NOW);
  assert.equal(groups.working[0]!.title, null);
  assert.equal(activityList(input(), NOW).working.length, 0);
});
