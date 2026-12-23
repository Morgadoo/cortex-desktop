/**
 * One row per piece of work: the ended replies of a code task or a chat, which after a restart are
 * known only from the registry of runs, go inside the row of that task or chat (change
 * `activity-one-row-per-task`). `activityList` still lists them all. Only the reply that the row
 * itself is about is not said twice.
 */
import type { ActivityGroups, ActivityInput, ActivityRow, RowKind } from './activity-model';

export interface WorkRow extends ActivityRow {
  /** Ended replies of the same task or chat, newest first. */
  earlier?: ActivityRow[];
}

/** Rows about how the last reply ended, not about one that waits or works now. */
const ABOUT_LAST: ReadonlySet<RowKind> = new Set(['limit', 'unverified', 'failed', 'review', 'finished']);

/** The groups of the list, with their earlier replies inside the rows. */
export type WorkGroups = Record<keyof ActivityGroups, WorkRow[]>;

export function foldAttempts(groups: ActivityGroups, input: Pick<ActivityInput, 'codeTasks' | 'liveRuns'>): WorkGroups {
  const taskOf = new Map<string, string>();
  const lastOf = new Map<string, string | undefined>();
  for (const { task } of input.codeTasks) {
    lastOf.set(task.id, task.lastRun?.runId ?? undefined);
    for (const id of task.conversations) taskOf.set(id, task.id);
  }
  // By conversation, never by title: two tasks can have the same one.
  const workOf = (conversation: string) => {
    const task = taskOf.get(conversation);
    return task ? `task:${task}` : `chat:${conversation}`;
  };
  const attempts = new Map<string, string>();
  const chatOf = new Map<string, string>();
  for (const run of input.liveRuns ?? [])
    if (run.origin === 'app' && run.conversationId) {
      attempts.set(run.id, workOf(run.conversationId));
      chatOf.set(run.id, run.conversationId);
    }
  // The registry's row names no chat; with it, the row opens the chat instead of the run's own page.
  const inChat = (row: ActivityRow): ActivityRow => (row.runId && chatOf.has(row.runId) ? { ...row, conversationId: chatOf.get(row.runId)! } : row);

  const rows: WorkRow[] = [groups.needsYou, groups.working, groups.toReview, groups.done, groups.older].flat();
  const owners = new Map<string, WorkRow>();
  for (const row of rows) {
    if (row.runId) continue;
    const work = row.codeTaskId ? `task:${row.codeTaskId}` : row.conversationId ? workOf(row.conversationId) : null;
    if (work && !owners.has(work)) owners.set(work, row);
  }
  const earlier = new Map<WorkRow, ActivityRow[]>();
  const folded = new Set<ActivityRow>();
  /** A task remembers which run was its last; a chat's row says how its newest reply ended. */
  const itself = (owner: WorkRow, row: ActivityRow, newest: boolean) => ABOUT_LAST.has(owner.kind) && (owner.codeTaskId ? lastOf.get(owner.codeTaskId) === row.runId : !owner.runId && newest && owner.kind === row.kind);
  const seen = new Set<string>();
  // The ended rows come newest first, so without an owner the newest reply becomes it.
  for (const row of [...groups.done, ...groups.older]) {
    const work = row.runId ? attempts.get(row.runId) : undefined;
    if (!work) continue;
    const owner = owners.get(work);
    if (!owner) {
      owners.set(work, row);
      continue;
    }
    folded.add(row);
    const newest = !seen.has(work);
    seen.add(work);
    if (!itself(owner, row, newest)) earlier.set(owner, [...(earlier.get(owner) ?? []), inChat(row)]);
  }
  const keep = (list: ActivityRow[]): WorkRow[] => list.filter((row) => !folded.has(row)).map((row) => (earlier.has(row) ? { ...row, earlier: earlier.get(row) } : row));
  return { needsYou: keep(groups.needsYou), working: keep(groups.working), toReview: keep(groups.toReview), done: keep(groups.done).map(inChat), older: keep(groups.older).map(inChat) };
}
