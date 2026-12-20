/** Board grouping keeps reviews, failures and upcoming runs distinct. */
import assert from 'node:assert/strict';
import test from 'node:test';
import type { Task } from '../core/generated/ipc';
import type { ActivityRow } from './activity-model';
import { boardRows, columns } from './activity-board';
test('each row lands once; only future enabled occurrences join the queue', () => {
  const rows = ['review', 'approval', 'failed', 'queued', 'finished', 'running'].map((kind) => ({ kind, at: 1 }) as ActivityRow);
  const tasks = [true, false].map((enabled) => ({ enabled, nextRun: '2026-01-01', id: 't' }) as Task);
  const b = boardRows(rows, tasks, 0);
  assert.deepEqual(
    columns.map((k) => b[k].length),
    [2, 1, 2, 1, 1]
  );
  assert.equal(b.interrupted[0], rows[2]);
  assert.equal(b.scheduled[1]!.taskId, 't');
  assert.equal(boardRows([], tasks, Date.parse('2026-01-02')).scheduled.length, 0);
});
