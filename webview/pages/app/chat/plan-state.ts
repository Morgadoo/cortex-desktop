/**
 * What the app may say about a plan the model wrote with `update_plan` (change `calm-long-runs`).
 * No DOM here: the tests import it.
 *
 * The model sends its whole list each time, and nothing tells the app that it still follows it. A
 * ticked step is done for good, so ticks are always shown. "In progress" goes wrong as soon as the
 * model moves on without saying so, so it is shown only while there is reason to believe it.
 */
import type { Part } from '../core/api';
import { type PluralForms, plural } from '../core/plural';

type ToolPart = Extract<Part, { kind: 'tool' }>;

export interface PlanStep {
  text: string;
  status: string;
}

export interface PlanState {
  steps: PlanStep[];
  done: number;
  /** The step being worked on, by its place, or null when the plan cannot say. */
  current: number | null;
}

/** With more calls finished than this since the last update, the current step is a guess. */
const FRESH_CALLS = 4;

const STEPS: PluralForms = { one: '{0} step', other: '{0} steps' };

const isPlan = (part: Part | undefined): part is ToolPart => part?.kind === 'tool' && part.name === 'update_plan';

function planSteps(part: ToolPart): PlanStep[] {
  const steps = part.arguments.steps;
  return Array.isArray(steps) ? steps.filter((s): s is PlanStep => Boolean(s) && typeof (s as PlanStep).text === 'string') : [];
}

/** The place of the reply's latest plan among its parts, or -1: the one that shows the list. */
export function latestPlan(parts: readonly Part[]): number {
  let at = parts.length - 1;
  while (at >= 0 && !isPlan(parts[at])) at -= 1;
  return at;
}

/** The plan at `index`. `live` is whether the reply still runs: in a finished one nothing is under way. */
export function planState(parts: readonly Part[], index: number, live: boolean): PlanState {
  const part = parts[index];
  const steps = isPlan(part) ? planSteps(part) : [];
  const done = steps.filter((s) => s.status === 'done').length;
  const since = parts.slice(index + 1).filter((p) => p.kind === 'tool' && p.output !== null).length;
  const at = steps.findIndex((s) => s.status === 'in_progress');
  return { steps, done, current: live && done > 0 && at >= 0 && since <= FRESH_CALLS ? at : null };
}

/** How far the plan is: its size until the model reports a step done, then the count. */
export function planProgress({ steps, done }: PlanState): string {
  return done ? `${done} of ${steps.length} done` : plural(steps.length, STEPS);
}

/** What a plan update shows, for the live reply to redraw it only when that changes. */
export function planKey(parts: readonly Part[], index: number, live: boolean): string {
  const { done, current } = planState(parts, index, live);
  return `${index === latestPlan(parts)}:${done}:${current}`;
}
