/**
 * The one vocabulary for work in progress (change `parallel-work-clarity`): code tasks, agent
 * runs and routine runs all show one of six states, with the same words in the sidebar, the
 * board, the Code page, Activity and the Agents badge. Before, a task that never started read
 * "Queued" on the board and "Inactive" on its badge, and Activity listed under "Needs you" what
 * the board called "To review".
 *
 *   Queued       not started yet: waiting for a free slot, or for its first message
 *   Working      the assistant is on it
 *   Needs you    waiting for approval, an answer or a decision after a limit
 *   To review    finished with changes for the person to look at
 *   Completed    finished, nothing left to look at (merged included)
 *   Interrupted  stopped before the end: it failed, or its folder is gone
 *
 * No DOM here, so the mapping is unit-tested. The English words are the string catalog's keys;
 * the page shows them translated.
 */
import type { CodeTask, TaskActivity, Unverified } from './generated/ipc';
import { plural } from './plural';

export type WorkState = 'queued' | 'working' | 'needsYou' | 'toReview' | 'done' | 'interrupted';

export const UNVERIFIED: Record<Unverified, string> = {
  empty: 'The answer was empty.',
  announcement: 'The assistant only announced what it would do.',
  pseudoCall: 'The assistant wrote a tool call as text.',
  testsFailed: 'The tests failed.',
  noTest: 'No test was run.',
};

/** In the order work moves through them: the board's columns, left to right. */
export const WORK_STATES: readonly WorkState[] = ['queued', 'working', 'needsYou', 'toReview', 'done', 'interrupted'];

/** Each state's word, on badges, column heads and group heads. */
export const WORK_LABEL: Record<WorkState, string> = {
  queued: 'Queued',
  working: 'Working',
  needsYou: 'Needs you',
  toReview: 'To review',
  done: 'Completed',
  interrupted: 'Interrupted',
};

/** What each state means, for tooltips. */
export const WORK_MEANING: Record<WorkState, string> = {
  queued: 'Not started yet: it waits for a free slot or for its first message.',
  working: 'The assistant is working on it.',
  needsYou: 'Waiting for your approval or your answer, or stopped at a limit.',
  toReview: 'It finished with changes for you to review.',
  done: 'It finished; nothing is left to review.',
  interrupted: 'It stopped before finishing: it failed, or its folder is gone.',
};

/**
 * The state of a code task from the status the backend works out. A task with no run yet is
 * Queued (its first message starts it); an idle one that ran finished with nothing to review.
 * Exhaustive on purpose: a status kind added later is a type error here until it has a state.
 */
export function codeTaskState(activity: TaskActivity, task: Pick<CodeTask, 'lastRun'>): WorkState {
  switch (activity.kind) {
    case 'queued':
      return 'queued';
    case 'idle':
      return task.lastRun ? 'done' : 'queued';
    case 'running':
      return 'working';
    case 'needsYou':
      return activity.reason === 'failed' ? 'interrupted' : 'needsYou';
    case 'toReview':
    case 'prOpen':
      // An open pull request waits for review; its badge says what its checks say.
      return 'toReview';
    case 'closed':
    case 'merged':
    case 'archived':
      return 'done';
    case 'orphan':
      return 'interrupted';
    default:
      return unknownKind(activity);
  }
}

function unknownKind(activity: never): WorkState {
  // A status from a newer backend: shown where the person looks first rather than lost.
  void activity;
  return 'needsYou';
}

/**
 * The queue's line, for a queued task's tooltip and its chat: where it is and why it waits,
 * with the limit and where to change it.
 */
export function queueLine(position: number | null, limit: number): string {
  if (position === null) return 'Not started yet: write what it should do to start it.';
  return plural(
    limit,
    {
      one: 'Number {1} in the queue: it starts when one finishes (at most {0} at a time; change it in Settings).',
      other: 'Number {1} in the queue: it starts when one finishes (at most {0} at a time; change it in Settings).',
    },
    position
  );
}

/** What the Agents and Activity badges count, for their tooltips. */
export function needsYouTitle(count: number): string {
  return plural(count, { one: '{0} waiting for your approval or your answer', other: '{0} waiting for your approval or your answer' });
}

/** What a repository's count in the sidebar counts, for its tooltip. */
export function activeTasksTitle(count: number): string {
  return plural(count, { one: 'One active task (not archived)', other: '{0} active tasks (not archived)' });
}
