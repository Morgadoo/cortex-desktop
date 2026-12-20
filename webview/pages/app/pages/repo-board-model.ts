/**
 * The repository board's model (report 08 §5.4), apart from the page so it is tested without a
 * window: which column a task's status puts it in, the columns of one repository, when a task
 * last did something, and where the arrow keys move the focus. The columns come from the
 * backend's statuses; nothing here lets the user set one.
 */
import type { CodeTask, TaskActivity } from '../core/generated/ipc';
import { activityOf } from '../chat/code-status';
import { codeTaskState, WORK_STATES, type WorkState } from '../core/work-state';

/** A column is a state of the shared vocabulary (`core/work-state.ts`). */
export type Column = WorkState;

/** The columns, left to right. Interrupted shows only when a task is there (`visibleColumns`). */
export const COLUMNS: readonly Column[] = WORK_STATES;

export const HOME_GROUPS = ['needsYou', 'running', 'toReview', 'done'] as const;
type HomeGroup = (typeof HOME_GROUPS)[number];

/** Keep failure and merge distinct from other tasks in the same section. */
export function homeState(activity: TaskActivity, task: Pick<CodeTask, 'lastRun'>) {
  switch (codeTaskState(activity, task)) {
    case 'interrupted':
      return 'failed';
    case 'needsYou':
      return 'needsYou';
    case 'working':
      return 'running';
    case 'queued':
      return activity.kind === 'idle' ? 'needsYou' : 'queued';
    case 'toReview':
      return 'toReview';
    case 'done':
      return activity.kind === 'merged' || activity.kind === 'archived' ? activity.kind : 'done';
  }
}

export function homeGroups(tasks: readonly CodeTask[], statuses: ReadonlyMap<string, TaskActivity>) {
  const groups: Record<HomeGroup, CodeTask[]> = { needsYou: [], running: [], toReview: [], done: [] };
  for (const task of tasks) {
    const status = homeState(activityOf(task, statuses), task);
    const group = status === 'failed' ? 'needsYou' : status === 'queued' ? 'running' : status === 'merged' || status === 'archived' ? 'done' : status;
    groups[group].push(task);
  }
  return HOME_GROUPS.filter((key) => groups[key].length).map((key) => ({ key, tasks: groups[key] }));
}

/** The column of a task's status: its state in the shared vocabulary. */
export function columnOf(activity: TaskActivity, task: Pick<CodeTask, 'lastRun'> = { lastRun: null }): Column {
  return codeTaskState(activity, task);
}

/** The columns the board draws: all but an empty Interrupted, which would only add width. */
export function visibleColumns(columns: Record<Column, readonly CodeTask[]>): Column[] {
  return COLUMNS.filter((c) => c !== 'interrupted' || columns[c].length > 0);
}

/** When a task last did something: the newest of the status the page last received, its last run's end and its record's change. */
export function lastActivity(task: CodeTask, seen: ReadonlyMap<string, number>): number {
  const times = [seen.get(task.id) ?? 0, task.lastRun ? Date.parse(task.lastRun.at) : 0, Date.parse(task.updatedAt)];
  return Math.max(...times.map((t) => (Number.isNaN(t) ? 0 : t)));
}

/** How many of the repository's tasks are archived, for the switch's label. */
export function archivedCount(repoId: string, tasks: readonly CodeTask[]): number {
  return tasks.filter((t) => t.repoId === repoId && t.state === 'archived').length;
}

/**
 * The repository's tasks in their columns, the most recent activity first. Archived tasks only
 * when `showArchived`.
 */
export function boardColumns(repoId: string, tasks: readonly CodeTask[], statuses: ReadonlyMap<string, TaskActivity>, seen: ReadonlyMap<string, number>, showArchived: boolean): Record<Column, CodeTask[]> {
  const out: Record<Column, CodeTask[]> = { queued: [], working: [], needsYou: [], toReview: [], done: [], interrupted: [] };
  for (const task of tasks) {
    if (task.repoId !== repoId) continue;
    if (task.state === 'archived' && !showArchived) continue;
    out[columnOf(activityOf(task, statuses), task)].push(task);
  }
  for (const column of COLUMNS) out[column].sort((a, b) => lastActivity(b, seen) - lastActivity(a, seen));
  return out;
}

export interface Spot {
  col: number;
  row: number;
}

/**
 * Where a key moves the focus from `at`, given each column's number of cards; `null` for a key
 * the board does not use. Up and down stay in the column, left and right go to the nearest
 * column with cards (same row, or its last card), Home and End go to the column's ends.
 */
export function moveFocus(lengths: readonly number[], at: Spot, key: string): Spot | null {
  const count = lengths[at.col] ?? 0;
  switch (key) {
    case 'ArrowUp':
      return { col: at.col, row: Math.max(0, at.row - 1) };
    case 'ArrowDown':
      return { col: at.col, row: Math.min(count - 1, at.row + 1) };
    case 'Home':
      return { col: at.col, row: 0 };
    case 'End':
      return { col: at.col, row: Math.max(0, count - 1) };
    case 'ArrowLeft':
    case 'ArrowRight': {
      const step = key === 'ArrowLeft' ? -1 : 1;
      for (let col = at.col + step; col >= 0 && col < lengths.length; col += step) {
        const n = lengths[col] ?? 0;
        if (n > 0) return { col, row: Math.min(at.row, n - 1) };
      }
      return at;
    }
    default:
      return null;
  }
}
