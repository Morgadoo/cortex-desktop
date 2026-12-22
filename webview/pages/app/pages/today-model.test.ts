/**
 * The Hoje start screen's model: which sections show, in which order, from fixtures; what an
 * empty one teaches; what simple and advanced mode add; what a confidential chat leaves out; and
 * that its reads are the two local commands, never the network.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import { activeProjects, dayWindow, readToday, todayItems, todaySections, type Section, type TodayCommand, type TodayInput } from './today-model';
import type { ActivityInput } from './activity-model';
import type { ApprovalRequest } from '../core/api';
import type { Agent, CodeTask, ConversationSummary, Project, ProjectTask, Task, TasksOverview, TodayCalendar, TurnLimit } from '../core/generated/ipc';

const NOW = Date.parse('2026-12-17T12:00:00Z');
const hoursAgo = (h: number) => new Date(NOW - h * 3_600_000).toISOString();

function chat(id: string, over: Partial<ConversationSummary> = {}): ConversationSummary {
  return { id, title: `Chat ${id}`, archived: false, projectId: null, workdir: null, agentId: null, taskId: null, codeTaskId: null, unread: false, model: null, confidential: false, updatedAt: hoursAgo(1), ...over } as ConversationSummary;
}
const agent = (id: string): Agent => ({ id, name: `Agent ${id}`, model: 'anthropic/claude-haiku-5-5' }) as Agent;
const task = (id: string, over: Partial<Task> = {}): Task => ({ id, title: `Task ${id}`, agentId: null, model: null, needsYou: null, lastRun: null, lastConversation: null, lastStatus: null, ...over }) as Task;
const project = (id: string, over: Partial<Project> = {}): Project => ({ id, name: `Project ${id}`, instructions: '', tone: '', icon: '', libraryId: null, shareMode: 'cards', sources: [], ...over }) as Project;
const approval = (id: string, conversation: string): ApprovalRequest => ({
  request_id: id,
  conversation_id: conversation,
  connector_id: 'filesystem',
  tool_name: 'fs_write',
  input: { path: '/secret/plan.md' },
  reason: null,
  irreversible: false,
});
const noCalendar: TodayCalendar = { connected: false, events: [], linksReadAt: null, linksUnread: 0 };

function activity(over: Partial<ActivityInput> = {}): ActivityInput {
  return { approvals: [], live: new Map(), conversations: [], agents: [], tasks: [], codeTasks: [], approveInline: true, ...over };
}

function input(over: Partial<TodayInput> = {}): TodayInput {
  return { activity: activity(), projects: [], planned: [], calendar: noCalendar, advanced: false, shown: { today: true, projects: true, results: true }, place: '', ...over };
}

const ids = (sections: Section[]) => sections.map((s) => s.id);
const find = <K extends Section['id']>(sections: Section[], id: K) => sections.find((s) => s.id === id) as Extract<Section, { id: K }> | undefined;

/** A person with a project, an agent with a scheduled run, a pending approval and a reminder. */
function busy(over: Partial<TodayInput> = {}): TodayInput {
  const conversations = [chat('p-chat', { projectId: 'p1', title: 'Budget for the trip', updatedAt: hoursAgo(2) }), chat('run-1', { agentId: 'a1', taskId: 't1', updatedAt: hoursAgo(3) }), chat('ask', { agentId: 'a1' })];
  return input({
    activity: activity({ conversations, agents: [agent('a1')], tasks: [task('t1', { agentId: 'a1', title: 'Morning news' }), task('t2', { title: 'Call the bank' })], approvals: [approval('r1', 'ask')] }),
    projects: [project('p1', { name: 'Trip to Porto' })],
    planned: [
      { taskId: 't2', at: '2026-12-17T17:00:00Z' },
      { taskId: 't1', at: '2026-12-17T14:00:00Z' },
    ],
    ...over,
  });
}

test('a fresh profile gets one "Get started" section with the four suggestions, not empty sections', () => {
  const sections = todaySections(input(), NOW);
  assert.deepEqual(ids(sections), ['start']);
  assert.equal(find(sections, 'start')!.suggestions.length, 4);
  // The welcome's place still leads.
  const work = todaySections(input({ place: 'work' }), NOW);
  assert.equal(find(work, 'start')!.suggestions[0]!.text, 'Draft a clear email to my team about a delay');
});

test('a fresh profile with something waiting shows "Needs you" above the first steps', () => {
  const sections = todaySections(input({ activity: activity({ approvals: [approval('r1', 'c')] }) }), NOW);
  assert.deepEqual(ids(sections), ['needsYou', 'start']);
});

test('Today shows the stopped task’s reason and opens its confidential chat without showing either title', () => {
  const reasons = { cost: 'cost limit', time: 'time limit', steps: 'step limit', monthly: 'Monthly budget', future: 'Turn limit reached' };
  for (const [limit, reason] of Object.entries(reasons)) {
    const task = { id: 'k', title: 'Private task', conversations: ['first', 'second'], lastRun: { end: 'noChanges', at: hoursAgo(1), limit: limit as TurnLimit, conversationId: 'second', changes: null } } as CodeTask;
    const data = activity({ conversations: [chat('first'), chat('second', { confidential: true })], codeTasks: [{ task, activity: { kind: 'needsYou', reason: 'limit' } }] });
    const waiting = find(todaySections(input({ activity: data }), NOW), 'needsYou')!;
    assert.equal(waiting.total, 1);
    const row = waiting.rows[0]!;
    assert.deepEqual([row.action, row.conversationId, row.runId, row.title], ['open', 'second', null, null]);
    assert.ok(row.detail?.includes(reason));
  }
});

test('a busy day: needs you, today, active projects and results, in that order', () => {
  const sections = todaySections(busy(), NOW);
  assert.deepEqual(ids(sections), ['needsYou', 'today', 'projects', 'results', 'days']);
  assert.equal(find(sections, 'needsYou')!.rows[0]!.requestId, 'r1');
  const today = find(sections, 'today')!;
  assert.deepEqual(
    today.items.map((i) => i.title),
    ['Morning news', 'Call the bank']
  );
  assert.equal(today.empty, null);
  assert.equal(today.calendar, null);
  const projects = find(sections, 'projects')!;
  assert.equal(projects.items[0]!.project.name, 'Trip to Porto');
  assert.equal(projects.items[0]!.chatId, 'p-chat');
  assert.equal(projects.items[0]!.chatTitle, 'Budget for the trip');
  // The agent's scheduled run that finished is a result with its report.
  const results = find(sections, 'results')!;
  assert.equal(results.rows.length, 1);
  assert.equal(results.rows[0]!.action, 'report');
});

test('simple mode leaves Working out; advanced mode adds it after Needs you', () => {
  const running = busy();
  running.activity = { ...running.activity, live: new Map([['run-1', { startedAt: NOW - 60_000, error: null, question: null }]]) };
  assert.ok(!ids(todaySections(running, NOW)).includes('working'));
  const advanced = todaySections({ ...running, advanced: true }, NOW);
  assert.deepEqual(ids(advanced).slice(0, 2), ['needsYou', 'working']);
});

test('sections the person turned off are hidden; Needs you never is', () => {
  const sections = todaySections(busy({ shown: { today: false, projects: false, results: false, days: false } }), NOW);
  assert.deepEqual(ids(sections), ['needsYou']);
});

test('empty sections teach the next step: first reminder, first project, first agent', () => {
  // Someone who has chatted but made nothing else.
  const sections = todaySections(input({ activity: activity({ conversations: [chat('c1')] }) }), NOW);
  assert.deepEqual(ids(sections), ['today', 'projects', 'results', 'days']);
  assert.equal(find(sections, 'today')!.empty, 'firstReminder');
  assert.equal(find(sections, 'projects')!.items.length, 0);
  assert.equal(find(sections, 'results')!.rows.length, 0);
});

test('a schedule with nothing left today says so; agents with no results this week hide the section', () => {
  const sections = todaySections(busy({ planned: [] }), NOW);
  assert.equal(find(sections, 'today')!.empty, 'nothingLeft');
  const quiet = busy();
  quiet.activity = { ...quiet.activity, conversations: quiet.activity.conversations.filter((c) => c.id !== 'run-1') };
  assert.ok(!ids(todaySections(quiet, NOW)).includes('results'));
});

test('Today waits for its reads instead of saying "nothing"', () => {
  assert.ok(!ids(todaySections(busy({ planned: null }), NOW)).includes('today'));
  assert.ok(!ids(todaySections(busy({ calendar: null }), NOW)).includes('today'));
});

test('calendar events join the runs: day-long first, then by time; the read time of a link is kept', () => {
  const calendar: TodayCalendar = {
    connected: true,
    events: [
      { title: 'Dentist', calendar: 'Home', at: '2026-12-17T10:00:00Z', allDay: false },
      { title: 'Holiday', calendar: 'Home', at: '2026-12-17T00:00:00Z', allDay: true },
    ],
    linksReadAt: '2026-12-17T07:00:00Z',
    linksUnread: 0,
  };
  const items = todayItems([{ taskId: 't1', at: '2026-12-17T09:00:00Z' }], [task('t1')], calendar);
  assert.deepEqual(
    items.map((i) => i.title),
    ['Holiday', 'Task t1', 'Dentist']
  );
  const today = find(todaySections(busy({ calendar }), NOW), 'today')!;
  assert.deepEqual(today.calendar, { readAt: Date.parse('2026-12-17T07:00:00Z'), unread: 0, links: true });
  // A run of a task that no longer exists is left out.
  assert.equal(todayItems([{ taskId: 'gone', at: '2026-12-17T09:00:00Z' }], [], null).length, 0);
});

test('a project whose latest chat is confidential shows no title (R5.10)', () => {
  const items = activeProjects([project('p1'), project('p2')], [chat('secret', { projectId: 'p1', confidential: true, title: 'Salary talks' }), chat('old', { projectId: 'p2', updatedAt: hoursAgo(48) })]);
  assert.equal(items[0]!.project.id, 'p1');
  assert.equal(items[0]!.chatTitle, null);
  assert.equal(items[0]!.confidential, true);
  assert.ok(!JSON.stringify(items).includes('Salary talks'));
});

test('active projects: newest chat first, projects without chats after, at most three shown', () => {
  const projects = [project('a'), project('b'), project('c'), project('d')];
  const conversations = [chat('1', { projectId: 'c', updatedAt: hoursAgo(1) }), chat('2', { projectId: 'b', updatedAt: hoursAgo(5) }), chat('3', { projectId: 'b', archived: true, updatedAt: hoursAgo(0) })];
  assert.deepEqual(
    activeProjects(projects, conversations).map((i) => i.project.id),
    ['c', 'b', 'a', 'd']
  );
  const sections = todaySections(input({ projects, activity: activity({ conversations }) }), NOW);
  const shown = find(sections, 'projects')!;
  assert.equal(shown.items.length, 3);
  assert.equal(shown.total, 4);
});

test('the reads are the two local commands for the local day, and nothing else', async () => {
  const calls: TodayCommand[] = [];
  const fetchBefore = globalThis.fetch;
  globalThis.fetch = (() => {
    throw new Error('Hoje must not use the network');
  }) as typeof fetch;
  try {
    const now = new Date(2026, 11, 17, 15, 30);
    const reads = await readToday(async <T>(command: TodayCommand, args: Record<string, unknown>) => {
      calls.push(command);
      if (command === 'chat_calendar_today') {
        assert.equal(args.day, '2026-12-17');
        return noCalendar as T;
      }
      return [{ taskId: 't', at: '2026-12-17T17:00:00Z' }] as T;
    }, now);
    // Today's runs, tomorrow's runs (audit M1) and today's calendar: local reads only.
    assert.deepEqual(calls.sort(), ['chat_calendar_today', 'chat_task_calendar', 'chat_task_calendar']);
    assert.equal(reads.planned.length, 1);
    const { from, to } = dayWindow(now);
    assert.equal(from.getHours(), 0);
    assert.equal(to.getHours(), 23);
  } finally {
    globalThis.fetch = fetchBefore;
  }
});

test('a failed read counts as empty, so the screen still draws', async () => {
  const reads = await readToday(() => Promise.reject(new Error('down')), new Date(NOW));
  assert.deepEqual(reads.planned, []);
  assert.deepEqual(reads.tomorrow, []);
  assert.equal(reads.calendar.connected, false);
});

/** A project task for the overview fixtures (R4.9). */
function todo(id: string, over: Partial<ProjectTask> = {}): ProjectTask {
  return { id, title: `Todo ${id}`, note: '', due: null, remindAt: null, remindedAt: null, status: 'open', by: { kind: 'person' }, source: null, createdAt: hoursAgo(30), changedAt: hoursAgo(30), doneAt: null, ...over };
}

test('tasks due or reminding today join Today, and a project shows its next step (R4.9)', () => {
  const day = dayWindow(new Date(NOW)).day;
  const due = todo('due', { due: day });
  const timed = todo('timed', { remindAt: new Date(NOW + 2 * 3_600_000).toISOString() });
  const tasks: TasksOverview = {
    lists: [
      { projectId: 'p1', state: 'active', open: 2, next: due },
      { projectId: 'p2', state: 'paused', open: 0, next: null },
    ],
    due: [{ projectId: 'p1', task: due }],
    reminders: [{ projectId: '', task: timed }],
    tomorrow: [],
    undated: [],
  };
  const sections = todaySections(busy({ tasks, projects: [project('p1', { name: 'Trip to Porto' }), project('p2')] }), NOW);
  const today = find(sections, 'today')!;
  const mine = today.items.filter((i) => i.kind === 'task');
  assert.deepEqual(
    mine.map((i) => [i.kind === 'task' && i.taskId, i.kind === 'task' && i.timed, i.kind === 'task' && i.projectId]),
    [
      ['due', false, 'p1'],
      ['timed', true, ''],
    ]
  );
  assert.equal(today.items[0]!.key, mine[0]!.key, 'a task due with no time comes before what has a time');
  assert.equal(today.empty, null);
  const projects = find(sections, 'projects')!;
  assert.deepEqual(
    projects.items.map((i) => [i.project.id, i.next]),
    [['p1', 'Todo due']],
    'the paused project is not active'
  );
  // Without the overview (still loading, or a failed read) the screen is as before.
  assert.ok(!find(todaySections(busy(), NOW), 'today')!.items.some((i) => i.kind === 'task'));
  assert.equal(find(todaySections(busy(), NOW), 'projects')!.items[0]!.next, null);
});

test('a failed run is a failed result with why, never a finished one (R6.23)', () => {
  // The audit's run: its chat was made, then the app closed under it; the next start closed it.
  const failed = busy();
  failed.activity = {
    ...failed.activity,
    tasks: [task('t1', { agentId: 'a1', title: 'Morning news', lastStatus: 'failed', lastConversation: 'run-1', runs: [{ conversationId: 'run-1', at: hoursAgo(3), status: 'failed', problem: { kind: 'interrupted' } }] })],
  };
  const results = find(todaySections(failed, NOW), 'results')!;
  assert.equal(results.rows[0]!.kind, 'failed');
  assert.deepEqual(results.rows[0]!.problem, { kind: 'interrupted' });
  // One that stopped before it had a chat is a result too, as its task.
  const early = busy();
  early.activity = {
    ...early.activity,
    tasks: [task('t2', { agentId: 'a1', title: 'Call the bank', lastStatus: 'failed', lastConversation: '', lastRun: hoursAgo(1), runs: [{ conversationId: '', at: hoursAgo(1), status: 'failed', problem: { kind: 'notStarted' } }] })],
  };
  const rows = find(todaySections(early, NOW), 'results')!.rows;
  const row = rows.find((r) => r.taskId === 't2')!;
  assert.deepEqual([row.kind, row.source, row.title], ['failed', 'scheduled', 'Call the bank']);
});

/**
 * Audit M1: the person with four open tasks without dates and a reminder for tomorrow saw
 * "Nothing is scheduled today". Now "Today" lists the open tasks after what is due, the project
 * row says how many are open, and "Tomorrow" lists the reminder and tomorrow's routine.
 */
test('Hoje shows the work: open tasks after what is due, open counts, and Tomorrow (audit M1)', () => {
  const day = dayWindow(new Date(NOW)).day;
  const tomorrowAt = (h: number) => {
    const d = new Date(NOW);
    return new Date(d.getFullYear(), d.getMonth(), d.getDate() + 1, h).toISOString();
  };
  const late = todo('late', { due: '2026-12-10', title: 'Pay the plumber' });
  const next = todo('next', { title: 'Choose the tiles' });
  const quotes = todo('quotes', { title: 'Ask for quotes', createdAt: hoursAgo(40) });
  const paint = todo('paint', { title: 'Buy paint', createdAt: hoursAgo(20) });
  const call = todo('call', { title: 'Call the electrician', remindAt: tomorrowAt(9) });
  const tasks: TasksOverview = {
    lists: [{ projectId: 'p1', state: 'active', open: 5, next }],
    due: [{ projectId: 'p1', task: late }],
    reminders: [],
    tomorrow: [{ projectId: 'p1', task: call }],
    undated: [
      { projectId: 'p1', task: quotes },
      { projectId: 'p1', task: next },
      { projectId: 'p1', task: paint },
    ],
  };
  const base = busy({ tasks, planned: [], projects: [project('p1', { name: 'Kitchen works' })], tomorrow: [{ taskId: 't1', at: tomorrowAt(8) }] });
  const sections = todaySections(base, NOW);
  assert.deepEqual(ids(sections), ['needsYou', 'today', 'projects', 'tomorrow', 'results', 'days']);
  const today = find(sections, 'today')!;
  assert.deepEqual(
    today.items.map((i) => [i.title, i.kind === 'task' && i.overdue, i.kind === 'task' && i.undated]),
    [
      ['Pay the plumber', true, false],
      ['Ask for quotes', false, true],
      ['Buy paint', false, true],
    ],
    'overdue first, then the open tasks oldest first; the next step stays with its project'
  );
  assert.equal(today.empty, null);
  assert.ok(!today.items.some((i) => i.title === 'Call the electrician'), 'tomorrow is not today');
  assert.equal(day.length, 10);
  const projects = find(sections, 'projects')!;
  assert.deepEqual([projects.items[0]!.next, projects.items[0]!.open], ['Choose the tiles', 5]);
  const tomorrow = find(sections, 'tomorrow')!;
  assert.deepEqual(
    tomorrow.items.map((i) => [i.kind, i.title]),
    [
      ['run', 'Morning news'],
      ['task', 'Call the electrician'],
    ],
    "tomorrow's routine and reminder, by time"
  );
  // Nothing tomorrow, still loading, or turned off: no "Tomorrow" heading at all.
  assert.ok(!ids(todaySections({ ...base, tomorrow: [], tasks: { ...tasks, tomorrow: [] } }, NOW)).includes('tomorrow'));
  assert.ok(!ids(todaySections({ ...base, tomorrow: null }, NOW)).includes('tomorrow'));
  assert.ok(!ids(todaySections({ ...base, shown: { ...base.shown, tomorrow: false } }, NOW)).includes('tomorrow'));
});

test('a paused project keeps its open tasks and its tomorrow out of Hoje', () => {
  const tasks: TasksOverview = {
    lists: [{ projectId: 'p2', state: 'paused', open: 2, next: null }],
    due: [],
    reminders: [],
    tomorrow: [{ projectId: 'p2', task: todo('x', { due: '2099-01-01' }) }],
    undated: [{ projectId: 'p2', task: todo('y') }],
  };
  const sections = todaySections(busy({ tasks, planned: [], tomorrow: [] }), NOW);
  assert.ok(!find(sections, 'today')!.items.some((i) => i.kind === 'task'));
  assert.ok(!ids(sections).includes('tomorrow'));
});

test('a run started in the terminal shows Working in simple mode, even on a fresh profile', () => {
  const run = {
    formatVersion: 1,
    id: 'r1',
    kind: 'headless',
    origin: 'terminal',
    tool: 'cortex',
    title: 'Count',
    model: 'openai/test-model',
    workspace: null,
    conversationId: null,
    state: 'running',
    step: null,
    waiting: null,
    cost: { usd: 0, known: false },
    tokens: { input: 0, output: 0, cached: 0 },
    startedAt: new Date(NOW - 60_000).toISOString(),
    heartbeatAt: new Date(NOW - 1_000).toISOString(),
    endedAt: null,
    pid: 1,
    pidStartedAt: null,
    transcript: { events: null, conversation: null, external: null },
    control: false,
    interrupted: false,
  } as const;
  const sections = todaySections(input({ activity: { ...activity(), liveRuns: [run] } }), NOW);
  const working = sections.find((s) => s.id === 'working');
  assert.ok(working && working.id === 'working');
  assert.equal(working.rows[0]!.source, 'terminal');
});
