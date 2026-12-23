/** A board groups the same actionable rows and adds upcoming routine occurrences. */
import type { Task } from '../core/generated/ipc';
import type { WorkRow } from './activity-attempts';
import { ROW_STATE } from './activity-model';
export const columns = ['needsYou', 'working', 'scheduled', 'done', 'interrupted'] as const;
export type Column = (typeof columns)[number];
export function boardRows(rows: WorkRow[], tasks: Task[], now: number) {
  const board: Record<Column, WorkRow[]> = { needsYou: [], working: [], scheduled: [], done: [], interrupted: [] };
  for (const row of rows) {
    const state = ROW_STATE[row.kind];
    board[state === 'toReview' ? 'needsYou' : state === 'queued' ? 'scheduled' : state].push(row);
  }
  for (const t of tasks) {
    if (!t.enabled || !t.nextRun || !(Date.parse(t.nextRun) > now)) continue;
    board.scheduled.push({
      key: `next:${t.id}`,
      kind: 'queued',
      source: 'scheduled',
      title: t.title,
      detail: null,
      place: 'computer',
      model: t.model,
      action: 'open',
      at: Date.parse(t.nextRun),
      conversationId: null,
      requestId: null,
      taskId: t.id,
      codeTaskId: null,
      agentId: t.agentId,
      prUrl: null,
      problem: null,
      runId: null,
      note: null,
    });
  }
  board.scheduled.sort((a, b) => a.at - b.at);
  return board;
}
