/**
 * A project's tasks and its next step (roadmap R4.9), without the window: how a list is grouped
 * and ordered, which task the page offers as the next step when none is chosen, how a due day and
 * a reminder read, how the day and time fields are parsed, and what the overview of every list
 * (`chat_tasks_overview`) gives the Hoje screen and the Projects page. `pages/project-tasks.ts`
 * draws a list and `chat/todo-cards.ts` what the assistant did to one; both read it through here.
 */
import type { ProjectState, ProjectTask, TaskList, TaskRef, TasksOverview } from './generated/ipc';
import { dateLabel, nextRunLabel, timeLabel } from './clock';

/** The id that names the person's own list, outside any project. */
export const OWN_LIST = '';

/** A list cut into what the page draws. */
export interface TaskGroups {
  /** The next step the person chose, when it is still open. */
  next: ProjectTask | null;
  /** What to offer as the next step when none is chosen: Cortex's suggestion, else the page's. */
  suggested: ProjectTask | null;
  /** Whether `suggested` is Cortex's (stored, dismissable) or only the page's own hint. */
  suggestedBy: 'cortex' | 'page' | null;
  /** Cortex's proposals, waiting for the person. */
  proposed: ProjectTask[];
  /** The open tasks: the next step first, then by due day, then as they were added. */
  open: ProjectTask[];
  /** The done tasks, the latest first. */
  done: ProjectTask[];
}

/** `YYYY-MM-DD` of a date where the person is. */
export function localDay(at: Date): string {
  const pad = (n: number) => String(n).padStart(2, '0');
  return `${at.getFullYear()}-${pad(at.getMonth() + 1)}-${pad(at.getDate())}`;
}

/** Open tasks in reading order: by due day (none last), then as they were added. */
function byDue(a: ProjectTask, b: ProjectTask): number {
  if (a.due !== b.due) return (a.due ?? '9999') < (b.due ?? '9999') ? -1 : 1;
  return a.createdAt < b.createdAt ? -1 : a.createdAt > b.createdAt ? 1 : 0;
}

/**
 * The task the page itself offers as the next step when nothing is chosen or suggested: the open
 * task due soonest, else the oldest. Offered only when there is a choice to make (two or more
 * open tasks); it is never written anywhere until the person accepts it.
 */
export function pageSuggestion(open: readonly ProjectTask[]): ProjectTask | null {
  if (open.length < 2) return null;
  return [...open].sort(byDue)[0] ?? null;
}

export function groups(list: TaskList): TaskGroups {
  const of = (status: ProjectTask['status']) => list.tasks.filter((t) => t.status === status);
  const openTasks = of('open');
  const next = openTasks.find((t) => t.id === list.next) ?? null;
  const fromCortex = next ? null : (openTasks.find((t) => t.id === list.suggestedNext) ?? null);
  const suggested = next ? null : (fromCortex ?? pageSuggestion(openTasks));
  const open = [...openTasks].sort((a, b) => Number(b.id === next?.id) - Number(a.id === next?.id) || byDue(a, b));
  const done = of('done').sort((a, b) => ((a.doneAt ?? '') < (b.doneAt ?? '') ? 1 : -1));
  return { next, suggested, suggestedBy: suggested ? (fromCortex ? 'cortex' : 'page') : null, proposed: of('proposed'), open, done };
}

/** How many tasks are open: the Tasks tab's count. */
export function openCount(list: TaskList): number {
  return list.tasks.filter((t) => t.status === 'open').length;
}

/** Whether an open task's due day has passed. */
export function overdue(task: ProjectTask, now: Date = new Date()): boolean {
  return task.status === 'open' && task.due !== null && task.due < localDay(now);
}

/** A due day in words: today, tomorrow, yesterday, else the date as the language writes it. */
export function dueLabel(due: string, language: string, now: Date = new Date()): string {
  const day = (offset: number) => localDay(new Date(now.getFullYear(), now.getMonth(), now.getDate() + offset));
  if (due === day(0)) return 'Today';
  if (due === day(1)) return 'Tomorrow';
  if (due === day(-1)) return 'Yesterday';
  return dateLabel(due, language);
}

/** A reminder's time in words: still to come as a next run reads, a past one as its day and time. */
export function remindLabel(at: string, language: string, now: Date = new Date()): string {
  const when = new Date(at);
  if (when.getTime() >= now.getTime() || localDay(when) === localDay(now)) return nextRunLabel(when, now);
  return `${dateLabel(localDay(when), language)} ${timeLabel(when)}`;
}

/**
 * A day as the person typed it, as `YYYY-MM-DD`: that form itself (what a date field gives), or
 * day/month/year with `/`, `.` or `-` (what WebKitGTK's plain field gets). `null` when it is not
 * a day.
 */
export function parseDay(text: string): string | null {
  const t = text.trim();
  let y: number, m: number, d: number;
  const iso = /^(\d{4})-(\d{1,2})-(\d{1,2})$/.exec(t);
  const dmy = /^(\d{1,2})[/.-](\d{1,2})[/.-](\d{4})$/.exec(t);
  if (iso) [y, m, d] = [Number(iso[1]), Number(iso[2]), Number(iso[3])];
  else if (dmy) [y, m, d] = [Number(dmy[3]), Number(dmy[2]), Number(dmy[1])];
  else return null;
  const date = new Date(y, m - 1, d);
  if (date.getFullYear() !== y || date.getMonth() !== m - 1 || date.getDate() !== d) return null;
  return localDay(date);
}

/** A time as the person typed it, as `HH:MM`: "9", "9:30", "09h30", "9.30". */
export function parseTime(text: string): string | null {
  const m = /^(\d{1,2})(?:[:h.](\d{2}))?h?$/i.exec(text.trim());
  if (!m) return null;
  const [hours, minutes] = [Number(m[1]), Number(m[2] ?? 0)];
  if (hours > 23 || minutes > 59) return null;
  return `${String(hours).padStart(2, '0')}:${String(minutes).padStart(2, '0')}`;
}

/** The moment a local day and time name, as the backend stores it. */
export function remindAt(day: string, time: string): string {
  const [y, m, d] = day.split('-').map(Number);
  const [hours, minutes] = time.split(':').map(Number);
  return new Date(y!, m! - 1, d!, hours, minutes).toISOString();
}

/** Two reminder times one click away: in an hour, and tomorrow morning at nine. */
export function quickReminders(now: Date = new Date()): { id: 'hour' | 'tomorrow'; at: string }[] {
  const hour = new Date(now.getTime() + 3_600_000);
  hour.setSeconds(0, 0);
  const tomorrow = new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1, 9, 0);
  return [
    { id: 'hour', at: hour.toISOString() },
    { id: 'tomorrow', at: tomorrow.toISOString() },
  ];
}

// -------------------------------------------------------------------------------------------
// The overview

/** A project's list in the overview, or `undefined` when it has none yet (active, nothing open). */
export function summaryOf(overview: TasksOverview | null, projectId: string) {
  return overview?.lists.find((l) => l.projectId === projectId);
}

/** A project's state; a project that has no list yet is active. */
export function stateOf(overview: TasksOverview | null, projectId: string): ProjectState {
  return summaryOf(overview, projectId)?.state ?? 'active';
}

/** The next step of each active project that chose one, by project id. */
export function activeNextSteps(overview: TasksOverview | null): Map<string, ProjectTask> {
  const out = new Map<string, ProjectTask>();
  for (const l of overview?.lists ?? []) if (l.projectId !== OWN_LIST && l.state === 'active' && l.next) out.set(l.projectId, l.next);
  return out;
}

/** Projects in the order the Projects page lists them: active first, then paused, then finished. */
export function byState<P extends { id: string }>(projects: readonly P[], overview: TasksOverview | null): P[] {
  const rank: Record<ProjectState, number> = { active: 0, paused: 1, done: 2 };
  return projects
    .map((p, i) => ({ p, i, r: rank[stateOf(overview, p.id)] }))
    .sort((a, b) => a.r - b.r || a.i - b.i)
    .map((x) => x.p);
}

/** One line of Hoje's "Today" for a task: due today or earlier, or reminding today. */
export interface TodayTask {
  key: string;
  projectId: string;
  task: ProjectTask;
  /** The reminder's time today, when it has one: the line shows it and sorts by it. */
  at: number | null;
  overdue: boolean;
}

/**
 * What Hoje lists from the tasks: each open task that is due today or earlier or reminds today,
 * once, overdue first, then those with a time by that time, then the rest. A paused or finished
 * project's tasks stay out: the person set them aside.
 */
export function todayTasks(overview: TasksOverview | null, now: Date = new Date()): TodayTask[] {
  if (!overview) return [];
  const resting = new Set(overview.lists.filter((l) => l.state !== 'active').map((l) => l.projectId));
  const seen = new Map<string, TodayTask>();
  const add = (r: TaskRef, at: number | null) => {
    if (resting.has(r.projectId)) return;
    const key = ['task', r.projectId, r.task.id].join(':');
    const had = seen.get(key);
    seen.set(key, { key, projectId: r.projectId, task: r.task, at: at ?? had?.at ?? null, overdue: overdue(r.task, now) });
  };
  for (const r of overview.due) add(r, null);
  for (const r of overview.reminders) add(r, r.task.remindAt ? Date.parse(r.task.remindAt) : null);
  return [...seen.values()].sort((a, b) => Number(b.overdue) - Number(a.overdue) || (a.at ?? Infinity) - (b.at ?? Infinity) || byDue(a.task, b.task));
}

/** The task ids that are an active project's next step: Hoje shows those with their project. */
function nextStepIds(overview: TasksOverview): Set<string> {
  return new Set([...activeNextSteps(overview).entries()].map(([projectId, t]) => `${projectId}:${t.id}`));
}

/**
 * The open tasks with no day and no reminder (audit M1): the rest of the work, oldest first, after
 * what is due on Hoje's "Today". An active project's next step stays out (its project row shows
 * it), and so do a paused or finished project's tasks.
 */
export function undatedTasks(overview: TasksOverview | null): TodayTask[] {
  if (!overview) return [];
  const resting = new Set(overview.lists.filter((l) => l.state !== 'active').map((l) => l.projectId));
  const next = nextStepIds(overview);
  return overview.undated
    .filter((r) => !resting.has(r.projectId) && !next.has(`${r.projectId}:${r.task.id}`))
    .map((r) => ({ key: ['task', r.projectId, r.task.id].join(':'), projectId: r.projectId, task: r.task, at: null, overdue: false }));
}

/**
 * What Hoje's "Tomorrow" lists from the tasks: each open task due tomorrow or reminding tomorrow,
 * once, with the reminder's time when it has one; a paused or finished project's stay out.
 */
export function tomorrowTasks(overview: TasksOverview | null): TodayTask[] {
  if (!overview) return [];
  const resting = new Set(overview.lists.filter((l) => l.state !== 'active').map((l) => l.projectId));
  return overview.tomorrow
    .filter((r) => !resting.has(r.projectId))
    .map((r) => ({ key: ['task', r.projectId, r.task.id].join(':'), projectId: r.projectId, task: r.task, at: r.task.remindAt ? Date.parse(r.task.remindAt) : null, overdue: false }));
}

/** How many tasks a project has open, from the overview; 0 before it is read. */
export function openOf(overview: TasksOverview | null, projectId: string): number {
  return summaryOf(overview, projectId)?.open ?? 0;
}

// -------------------------------------------------------------------------------------------
// What the assistant's task tools answer

/** A task as a task tool's answer carries it. */
export interface ToolTask {
  id: string;
  title: string;
  due: string | null;
  remindAt: string | null;
}

/** What a task tool answered, read from its JSON; `null` for anything else (an error's text). */
export interface TodoResult {
  /** The list it acted on: a project's id, or empty for the person's own. */
  list: string;
  task: ToolTask | null;
  /** The ids `propose_todos` filed. */
  proposed: string[];
  /** `update_todo` suggested the task as the next step. */
  suggestedNext: boolean;
  /** The title of the task `delete_todo` removed. */
  deleted: string | null;
}

export function todoResult(output: string | null | undefined): TodoResult | null {
  if (!output) return null;
  let raw: unknown;
  try {
    raw = JSON.parse(output);
  } catch {
    return null;
  }
  if (typeof raw !== 'object' || raw === null) return null;
  const o = raw as Record<string, unknown>;
  if (typeof o.list !== 'string') return null;
  const text = (v: unknown) => (typeof v === 'string' && v ? v : null);
  const t = (typeof o.task === 'object' && o.task !== null ? o.task : null) as Record<string, unknown> | null;
  const task = t && typeof t.id === 'string' && typeof t.title === 'string' ? { id: t.id, title: t.title, due: text(t.due), remindAt: text(t.remindAt) } : null;
  const deleted = typeof o.deleted === 'object' && o.deleted !== null ? text((o.deleted as Record<string, unknown>).title) : null;
  return {
    list: o.list,
    task,
    proposed: Array.isArray(o.proposed) ? o.proposed.filter((p): p is string => typeof p === 'string') : [],
    suggestedNext: o.suggestedNext === true,
    deleted,
  };
}

/** What can still be undone of a change the assistant made, given the list as it is now. */
export type Undo = 'remove' | 'reopen' | null;

/**
 * Whether the chat still offers Undo for a tool's change: an added task that is still open in
 * the list can be removed; a completed one that is still done can be opened again. Anything
 * else already moved on, and Undo would undo someone else's change.
 */
export function undoOf(tool: string, result: TodoResult, list: TaskList): Undo {
  const now = list.tasks.find((t) => t.id === result.task?.id);
  if (!now) return null;
  if (tool === 'add_todo' && now.status === 'open') return 'remove';
  if (tool === 'complete_todo' && now.status === 'done') return 'reopen';
  return null;
}

/** The proposals of one `propose_todos` call as the list has them now. */
export function proposalStates(result: TodoResult, list: TaskList): { waiting: ProjectTask[]; added: ProjectTask[]; declined: number } {
  const mine = result.proposed.map((id) => list.tasks.find((t) => t.id === id));
  const waiting = mine.filter((t): t is ProjectTask => t?.status === 'proposed');
  const added = mine.filter((t): t is ProjectTask => t?.status === 'open' || t?.status === 'done');
  return { waiting, added, declined: mine.length - waiting.length - added.length };
}

/**
 * Why the backend refused a change to a task list, by the code its message ends with
 * (`[task:<code>]`, `project_tasks.rs → Refusal`): the message itself is English, for the model.
 */
const REFUSALS: Record<string, string> = {
  'empty-title': 'Write what there is to do.',
  'no-such-task': 'This task is no longer in the list.',
  'still-proposal': 'This task is still a suggestion. Add it to the list first.',
  'not-proposal': 'This task was already added or left out.',
  'already-listed': 'This task is already in the list.',
  'done-next': 'A task that is done cannot be the next step.',
  'already-next': 'This task is already the next step.',
  'no-such-project': 'This project no longer exists.',
  'bad-day': 'The day was not understood.',
  'bad-time': 'The time was not understood.',
  'bad-minutes': 'The reminder is too far away.',
  'no-change': 'No changes were specified.',
  'no-proposals': 'No tasks were specified.',
  'unread': 'The task list cannot be read, so it was left as it is.',
  'stays-here': 'This task list is confidential: only a model on this computer can read it.',
};

/** The sentence for a refused change, for the person; `null` when `message` is not one. */
export function refusalText(message: string | null | undefined): string | null {
  const code = /\[task:([a-z-]+)\]/.exec(message ?? '')?.[1];
  return code ? (REFUSALS[code] ?? null) : null;
}

/** The highlighted task has its own editable row above the input. */
export function remainingTasks(g: TaskGroups) {
  const highlighted = g.next ?? g.suggested;
  return g.open.filter((t) => t.id !== highlighted?.id);
}
