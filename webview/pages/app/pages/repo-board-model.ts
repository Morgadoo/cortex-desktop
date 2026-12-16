/**
 * The repository board's model (report 08 §5.4), apart from the page so it is tested without a
 * window: which column a task's status puts it in, the columns of one repository, when a task
 * last did something, and where the arrow keys move the focus. The columns come from the
 * backend's statuses; nothing here lets the user set one.
 */
import type { CodeTask, TaskActivity } from '../core/generated/ipc';
import { activityOf } from '../chat/code-status';

export type Column = 'queued' | 'working' | 'needsYou' | 'toReview' | 'done';

/** The columns, left to right. */
export const COLUMNS: readonly Column[] = ['queued', 'working', 'needsYou', 'toReview', 'done'];

/**
 * The column of a status (design D2). Exhaustive on purpose: a status kind added later is a type
 * error here until it has a column.
 */
export function columnOf(activity: TaskActivity): Column {
  switch (activity.kind) {
    case 'queued':
    case 'idle':
      // Nothing running and nothing to review: the next step is the user's message.
      return 'queued';
    case 'running':
      return 'working';
    case 'needsYou':
    case 'orphan':
      // An orphan's worktree is gone: the user restores or forgets it.
      return 'needsYou';
    case 'prOpen':
      // A pull request waits for review; a failing check waits for the user ("Fix CI").
      return activity.ci === 'failing' ? 'needsYou' : 'toReview';
    case 'toReview':
      return 'toReview';
    case 'merged':
    case 'archived':
      return 'done';
    default:
      return unknownKind(activity);
  }
}

function unknownKind(activity: never): Column {
  // A status from a newer backend: shown where the user looks first rather than lost.
  void activity;
  return 'needsYou';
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
  const out: Record<Column, CodeTask[]> = { queued: [], working: [], needsYou: [], toReview: [], done: [] };
  for (const task of tasks) {
    if (task.repoId !== repoId) continue;
    if (task.state === 'archived' && !showArchived) continue;
    out[columnOf(activityOf(task, statuses))].push(task);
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
