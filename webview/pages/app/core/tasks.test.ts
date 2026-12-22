/**
 * The task list's rules in the window (R4.9): how a list is grouped and ordered, which next step
 * the page offers, how days and reminders read and are parsed, what the overview gives Hoje and
 * the Projects page, and when the chat still offers Undo for what the assistant changed.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import type { ProjectTask, TaskList, TasksOverview } from './generated/ipc';
import {
  activeNextSteps,
  byState,
  dueLabel,
  groups,
  remainingTasks,
  localDay,
  openCount,
  openOf,
  overdue,
  pageSuggestion,
  parseDay,
  parseTime,
  proposalStates,
  quickReminders,
  refusalText,
  remindAt,
  remindLabel,
  stateOf,
  todayTasks,
  todoResult,
  tomorrowTasks,
  undatedTasks,
  undoOf,
} from './tasks';

const NOW = new Date(2026, 11, 18, 12, 0);

function task(id: string, over: Partial<ProjectTask> = {}): ProjectTask {
  return {
    id,
    title: `Task ${id}`,
    note: '',
    due: null,
    remindAt: null,
    remindedAt: null,
    status: 'open',
    by: { kind: 'person' },
    source: null,
    createdAt: `2026-12-1${id.length}T09:00:00Z`,
    changedAt: '2026-12-10T09:00:00Z',
    doneAt: null,
    ...over,
  };
}
function list(tasks: ProjectTask[], over: Partial<TaskList> = {}): TaskList {
  return { tasks, next: null, suggestedNext: null, state: 'active', ...over };
}

test('a list is cut into the next step, proposals, open tasks in reading order and done ones', () => {
  const tasks = [
    task('a', { createdAt: '2026-12-10T09:00:00Z' }),
    task('b', { createdAt: '2026-12-11T09:00:00Z', due: '2026-12-25' }),
    task('c', { createdAt: '2026-12-12T09:00:00Z', due: '2026-12-20' }),
    task('d', { status: 'done', doneAt: '2026-12-15T09:00:00Z' }),
    task('e', { status: 'done', doneAt: '2026-12-17T09:00:00Z' }),
    task('f', { status: 'proposed' }),
    task('g', { status: 'declined' }),
  ];
  const g = groups(list(tasks, { next: 'a' }));
  assert.equal(g.next?.id, 'a');
  assert.deepEqual(
    remainingTasks(g).map((t) => t.id),
    ['c', 'b']
  );
  assert.equal(g.suggested, null, 'a chosen next step needs no suggestion');
  assert.deepEqual(
    g.open.map((t) => t.id),
    ['a', 'c', 'b'],
    'the next step, then by due day'
  );
  assert.deepEqual(
    g.done.map((t) => t.id),
    ['e', 'd'],
    'the latest done first'
  );
  assert.deepEqual(
    g.proposed.map((t) => t.id),
    ['f']
  );
  assert.equal(openCount(list(tasks)), 3);
});

test('with no next step the page offers one: Cortex\u2019s suggestion, else the task due soonest', () => {
  const tasks = [task('a', { createdAt: '2026-12-10T09:00:00Z' }), task('b', { due: '2026-12-25' }), task('c', { due: '2026-12-20' })];
  const own = groups(list(tasks));
  assert.deepEqual(
    remainingTasks(own).map((t) => t.id),
    ['b', 'a']
  );
  assert.deepEqual([own.next, own.suggested?.id, own.suggestedBy], [null, 'c', 'page']);
  const cortex = groups(list(tasks, { suggestedNext: 'a' }));
  assert.deepEqual([cortex.suggested?.id, cortex.suggestedBy], ['a', 'cortex']);
  // A next step that was completed is no next step; one task alone is no choice to make.
  assert.equal(groups(list([task('a', { status: 'done' })], { next: 'a' })).next, null);
  assert.equal(pageSuggestion([task('a')]), null);
  assert.equal(pageSuggestion([task('b'), task('a', { createdAt: '2026-12-01T09:00:00Z' })])?.id, 'a', 'no due days: the oldest');
});

test('a due day and a reminder read in words', () => {
  assert.equal(dueLabel('2026-12-18', 'pt', NOW), 'Today');
  assert.equal(dueLabel('2026-12-19', 'pt', NOW), 'Tomorrow');
  assert.equal(dueLabel('2026-12-17', 'pt', NOW), 'Yesterday');
  assert.match(dueLabel('2026-12-25', 'pt', NOW), /25/, 'any other day as a date');
  assert.ok(overdue(task('a', { due: '2026-12-17' }), NOW));
  assert.ok(!overdue(task('a', { due: '2026-12-18' }), NOW), 'due today is not late');
  assert.ok(!overdue(task('a', { due: '2026-12-01', status: 'done' }), NOW), 'done is never late');
  assert.match(remindLabel(new Date(2026, 11, 19, 9, 0).toISOString(), 'pt', NOW), /^Tomorrow at /);
  assert.match(remindLabel(new Date(2026, 11, 18, 9, 0).toISOString(), 'pt', NOW), /^Today at /, 'earlier today still reads as today');
  assert.match(remindLabel(new Date(2026, 11, 10, 9, 0).toISOString(), 'pt', NOW), /10.* \d{1,2}:\d{2}/, 'a past one as its day and time');
});

test('the day and time fields take what a person types', () => {
  assert.equal(parseDay('2026-12-25'), '2026-12-25');
  assert.equal(parseDay(' 25/12/2026 '), '2026-12-25');
  assert.equal(parseDay('5.1.2027'), '2027-01-05');
  assert.equal(parseDay('31/02/2027'), null, 'not a day');
  assert.equal(parseDay('sexta'), null);
  assert.equal(parseTime('9'), '09:00');
  assert.equal(parseTime('9:30'), '09:30');
  assert.equal(parseTime('09h30'), '09:30');
  assert.equal(parseTime('18h'), '18:00');
  assert.equal(parseTime('24:00'), null);
  assert.equal(parseTime('9:75'), null);
  const at = new Date(remindAt('2026-12-25', '09:30'));
  assert.deepEqual([localDay(at), at.getHours(), at.getMinutes()], ['2026-12-25', 9, 30], 'the local moment');
  const quick = quickReminders(NOW);
  assert.equal(new Date(quick[0]!.at).getTime() - NOW.getTime(), 3_600_000);
  const tomorrow = new Date(quick[1]!.at);
  assert.deepEqual([localDay(tomorrow), tomorrow.getHours()], ['2026-12-19', 9]);
});

function overview(): TasksOverview {
  const call = task('call', { due: '2026-12-18' });
  const late = task('late', { due: '2026-12-16' });
  const pill = task('pill', { remindAt: new Date(2026, 11, 18, 21, 0).toISOString() });
  const both = task('both', { due: '2026-12-18', remindAt: new Date(2026, 11, 18, 15, 0).toISOString() });
  const hotel = task('hotel', { due: '2026-12-18' });
  return {
    lists: [
      { projectId: 'clients', state: 'active', open: 3, next: call },
      { projectId: 'trip', state: 'paused', open: 1, next: hotel },
      { projectId: 'old', state: 'done', open: 0, next: null },
      { projectId: '', state: 'active', open: 1, next: pill },
    ],
    due: [
      { projectId: 'clients', task: late },
      { projectId: 'clients', task: call },
      { projectId: 'clients', task: both },
      { projectId: 'trip', task: hotel },
    ],
    reminders: [
      { projectId: 'clients', task: both },
      { projectId: '', task: pill },
    ],
    tomorrow: [
      { projectId: 'clients', task: task('soon', { due: '2026-12-19' }) },
      { projectId: 'trip', task: task('flight', { due: '2026-12-19' }) },
    ],
    undated: [
      { projectId: 'clients', task: task('tiles') },
      { projectId: 'trip', task: task('bags') },
      { projectId: '', task: task('mine') },
    ],
  };
}

test('open tasks with no date and tomorrow\u2019s tasks, for Hoje (audit M1)', () => {
  assert.deepEqual(
    undatedTasks(overview()).map((t) => t.task.id),
    ['tiles', 'mine'],
    'a paused project rests'
  );
  assert.deepEqual(
    tomorrowTasks(overview()).map((t) => t.task.id),
    ['soon']
  );
  assert.equal(openOf(overview(), 'clients'), 3);
  assert.equal(openOf(null, 'clients'), 0);
  // A project's next step is shown with its project, not again among the open tasks.
  const o = overview();
  o.undated.push({ projectId: 'clients', task: o.lists[0]!.next! });
  assert.ok(!undatedTasks(o).some((t) => t.task.id === 'call'));
});

test('the overview gives Hoje today\u2019s tasks once each, and each active project\u2019s next step', () => {
  const today = todayTasks(overview(), NOW);
  assert.deepEqual(
    today.map((t) => t.task.id),
    ['late', 'both', 'pill', 'call'],
    'overdue first, then by time, then the rest'
  );
  assert.ok(today[0]!.overdue && !today[1]!.overdue);
  assert.equal(today.find((t) => t.task.id === 'both')!.at, new Date(2026, 11, 18, 15, 0).getTime(), 'due and reminding: one line, with its time');
  assert.ok(!today.some((t) => t.projectId === 'trip'), 'a paused project rests');
  assert.deepEqual(todayTasks(null, NOW), []);
  const next = activeNextSteps(overview());
  assert.deepEqual([...next.keys()], ['clients'], 'not a paused project, not the person\u2019s own list');
  assert.equal(next.get('clients')!.id, 'call');
});

test('the Projects page lists active projects first; a project without a list is active', () => {
  const projects = [{ id: 'old' }, { id: 'trip' }, { id: 'new' }, { id: 'clients' }];
  assert.deepEqual(
    byState(projects, overview()).map((p) => p.id),
    ['new', 'clients', 'trip', 'old']
  );
  assert.equal(stateOf(overview(), 'new'), 'active');
  assert.equal(stateOf(null, 'trip'), 'active');
  assert.deepEqual(byState(projects, null), projects);
});

test('a task tool\u2019s answer is read as data, and anything else is not one', () => {
  const added = todoResult(JSON.stringify({ list: 'clients', task: { id: 't1', title: 'Ligar ao Rui', due: null, remindAt: '2026-12-19T09:00:00Z', done: false }, note: 'Added.' }));
  assert.deepEqual(added, { list: 'clients', task: { id: 't1', title: 'Ligar ao Rui', due: null, remindAt: '2026-12-19T09:00:00Z' }, proposed: [], suggestedNext: false, deleted: null });
  assert.deepEqual(todoResult(JSON.stringify({ list: '', proposed: ['a', 'b', 3] }))?.proposed, ['a', 'b']);
  assert.equal(todoResult(JSON.stringify({ list: '', deleted: { id: 't', title: 'Velha' } }))?.deleted, 'Velha');
  assert.equal(todoResult('Write the day as YYYY-MM-DD, not "sexta".'), null);
  assert.equal(todoResult(JSON.stringify({ task: { id: 't' } })), null, 'no list');
  assert.equal(todoResult(null), null);
});

test('Undo is offered only while the assistant\u2019s change still stands', () => {
  const result = todoResult(JSON.stringify({ list: '', task: { id: 'a', title: 'A' } }))!;
  assert.equal(undoOf('add_todo', result, list([task('a')])), 'remove');
  assert.equal(undoOf('add_todo', result, list([task('a', { status: 'done' })])), null, 'the person ticked it since');
  assert.equal(undoOf('add_todo', result, list([])), null, 'already undone');
  assert.equal(undoOf('complete_todo', result, list([task('a', { status: 'done' })])), 'reopen');
  assert.equal(undoOf('complete_todo', result, list([task('a')])), null, 'open again already');
  assert.equal(undoOf('update_todo', result, list([task('a')])), null);
});

test('proposals show as waiting, added or left out, as the list has them now', () => {
  const result = todoResult(JSON.stringify({ list: 'clients', proposed: ['a', 'b', 'c', 'd'] }))!;
  const now = proposalStates(result, list([task('a', { status: 'proposed' }), task('b'), task('c', { status: 'declined' })]));
  assert.deepEqual([now.waiting.map((t) => t.id), now.added.map((t) => t.id), now.declined], [['a'], ['b'], 2], 'a deleted one counts as left out');
});

test('a refusal is known by its code, whatever its English words', () => {
  assert.equal(refusalText('This task is not a proposal. [task:not-proposal]'), 'This task was already added or left out.');
  assert.equal(refusalText('Error: Write the day as YYYY-MM-DD. You gave "sexta". [task:bad-day]'), 'The day was not understood.');
  assert.equal(refusalText('The disk is full.'), null, 'any other failure keeps its own words');
  assert.equal(refusalText('Something new. [task:not-known-yet]'), null);
  assert.equal(refusalText(null), null);
});
