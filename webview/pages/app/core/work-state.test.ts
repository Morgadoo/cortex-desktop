/**
 * The one vocabulary for work in progress: each code task status maps to one of six states, the
 * same in every view, and the badges' tooltips say what they count.
 */
import assert from 'node:assert/strict';
import test from 'node:test';
import type { TaskActivity } from './generated/ipc';
import { activeTasksTitle, codeTaskState, needsYouTitle, queueLine, WORK_LABEL, WORK_MEANING, WORK_STATES, type WorkState } from './work-state';

const never = { lastRun: null };
const ran = { lastRun: { end: 'noChanges', at: '', changes: null } } as const;

test('six states, each with a word and a meaning', () => {
  assert.deepEqual(WORK_STATES, ['queued', 'working', 'needsYou', 'toReview', 'done', 'interrupted']);
  assert.deepEqual(
    WORK_STATES.map((s) => WORK_LABEL[s]),
    ['Queued', 'Working', 'Needs you', 'To review', 'Completed', 'Interrupted']
  );
  for (const s of WORK_STATES) assert.ok(WORK_MEANING[s].length > 20, s);
  // "Needs you" means an approval or an answer, nothing else.
  assert.match(WORK_MEANING.needsYou, /approval or your answer/);
});

test('every code task status has one state', () => {
  const cases: [TaskActivity, WorkState, typeof never | typeof ran][] = [
    [{ kind: 'queued', position: 3 }, 'queued', never],
    [{ kind: 'idle' }, 'queued', never],
    [{ kind: 'idle' }, 'done', ran],
    [{ kind: 'running' }, 'working', never],
    [{ kind: 'needsYou', reason: 'approval' }, 'needsYou', ran],
    [{ kind: 'needsYou', reason: 'question' }, 'needsYou', ran],
    [{ kind: 'needsYou', reason: 'failed' }, 'interrupted', ran],
    [{ kind: 'toReview' }, 'toReview', ran],
    [{ kind: 'prOpen', ci: 'failing' }, 'toReview', ran],
    [{ kind: 'merged' }, 'done', ran],
    [{ kind: 'archived' }, 'done', never],
    [{ kind: 'orphan' }, 'interrupted', ran],
  ];
  for (const [activity, state, task] of cases) assert.equal(codeTaskState(activity, task), state, JSON.stringify([activity, task.lastRun]));
  // A status from a newer backend lands where the person looks first.
  assert.equal(codeTaskState({ kind: 'later' } as unknown as TaskActivity, never), 'needsYou');
});

test('the queue says its place, the limit and where to change it', () => {
  assert.equal(queueLine(1, 3), 'Number 1 in the queue: it starts when one finishes (at most 3 at a time; change it in Settings).');
  assert.match(queueLine(null, 3), /Not started yet/);
});

test("the badges' tooltips say what they count", () => {
  assert.equal(needsYouTitle(2), '2 waiting for your approval or your answer');
  assert.equal(activeTasksTitle(1), 'One active task (not archived)');
  assert.equal(activeTasksTitle(4), '4 active tasks (not archived)');
});
