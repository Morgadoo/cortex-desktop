/**
 * Pure presentation rules for results recorded against one routine invocation.
 *
 * The backend has already resolved the `run-report` subtype into `output.report`.
 * This module deliberately does not use titles, artifact types, dates, live runs,
 * gallery items, the DOM, or IPC to fill in missing evidence.
 */
import type { Invocation, RoutineOutput, RoutineResults } from '../core/generated/ipc';

/** A recorded result with the invocation needed to validate its identity. */
export type RecordedRoutine = Extract<RoutineResults, { kind: 'recorded' }>;

/** The durable identity of one routine, distinct from a live activity attempt. */
export interface RoutineIdentity {
  agentId: string;
  taskId: string;
  chatId: string;
  runId: string;
}

/** The same durable identity in the command layer's shorter field names. */
export interface RecordedIdentity {
  agent: string;
  task: string;
  chat: string;
  run: string;
}

/** An output together with its stable, visible label. */
export interface RoutineOutputView {
  output: RoutineOutput;
  /** A label that distinguishes equal titles without using a path. */
  label: string;
  /** One-based ordinal among equal titles, or null when the title is unique. */
  ordinal: number | null;
}

/** The compact row and the results revealed by its More control. */
export interface CompactRoutineOutputs<T> {
  shown: T[];
  more: T[];
}

/** Keep the original compact result bar; expansion reveals the remainder. */
export const COMPACT_ROUTINE_OUTPUT_LIMIT = 4;

function presentId(value: unknown): value is string {
  return typeof value === 'string' && value.trim().length > 0;
}

/**
 * Whether an invocation belongs to exactly the expected routine.
 *
 * Agent name, model, effort, place, and timestamps are intentionally not
 * identity fields: a renamed agent or a later settings change must not select
 * another invocation. Missing or empty expected identities never match.
 */
export function matchesRoutineIdentity(invocation: Invocation | null | undefined, expected: RoutineIdentity | null | undefined): boolean {
  if (!invocation || !expected) return false;
  const recorded = invocation.agentRun;
  return (
    presentId(expected.agentId) &&
    presentId(expected.taskId) &&
    presentId(expected.chatId) &&
    presentId(expected.runId) &&
    recorded?.agentId === expected.agentId &&
    recorded?.taskId === expected.taskId &&
    invocation.chatId === expected.chatId &&
    recorded?.runId === expected.runId
  );
}

/**
 * Return recorded results only when their invocation matches every identity.
 * `unavailable`, legacy data without a task identity, and mismatches return
 * null; callers must not substitute another invocation or gallery output.
 */
export function recordedRoutineForIdentity(results: RoutineResults | null | undefined, expected: RoutineIdentity | null | undefined): RecordedRoutine | null {
  if (results?.kind !== 'recorded' || !matchesRoutineIdentity(results.invocation, expected)) return null;
  return results;
}

/** Validate a command result against the command layer's identity fields. */
export function recordedOutputsFor(result: RoutineResults | null | undefined, identity: RecordedIdentity): RoutineOutput[] | null {
  return recordedRoutineForIdentity(result, identity ? { agentId: identity.agent, taskId: identity.task, chatId: identity.chat, runId: identity.run } : null)?.outputs ?? null;
}

/**
 * Select the report only when exactly one output has the backend-resolved
 * report role. No report, or contradictory multiple reports, returns null.
 */
export function uniqueRoutineReport(outputs: readonly RoutineOutput[] | null | undefined): RoutineOutput | null {
  if (!outputs) return null;
  let report: RoutineOutput | null = null;
  for (const output of outputs) {
    if (!output.report) continue;
    if (report !== null) return null;
    report = output;
  }
  return report;
}

/**
 * Put the unique report first while preserving the relative order of all
 * other outputs. The input is not mutated. Invalid report evidence returns
 * null rather than pretending that an arbitrary document is the report.
 */
export function reportFirstRoutineOutputs(outputs: readonly RoutineOutput[]): RoutineOutput[] | null {
  const report = uniqueRoutineReport(outputs);
  if (report === null) return null;
  const index = outputs.indexOf(report);
  return [report, ...outputs.slice(0, index), ...outputs.slice(index + 1)];
}

/** Validate identity and report evidence, then return stable display order. */
export function recordedRoutineOutputs(results: RoutineResults | null | undefined, expected: RoutineIdentity | null | undefined): RoutineOutput[] | null {
  const recorded = recordedRoutineForIdentity(results, expected);
  return recorded ? reportFirstRoutineOutputs(recorded.outputs) : null;
}

/**
 * Label outputs in their supplied stable order. Equal titles receive
 * one-based numeric ordinals in that order, including the first duplicate;
 * unique titles remain unchanged. Label before splitting so expansion does
 * not renumber or otherwise change a result's identity in the visit.
 */
export function labelRoutineOutputs(outputs: readonly RoutineOutput[]): RoutineOutputView[] {
  const ordinals = titleOrdinals(outputs);
  return outputs.map((output, i) => {
    const ordinal = ordinals[i]!;
    return { output, label: ordinal === null ? output.title : `${output.title} (${ordinal})`, ordinal };
  });
}

/** For each title in order, which of its equals it is, or null when it is the only one. */
export function titleOrdinals(items: readonly { title: string }[]): (number | null)[] {
  const totals = new Map<string, number>();
  for (const { title } of items) totals.set(title, (totals.get(title) ?? 0) + 1);
  const seen = new Map<string, number>();
  return items.map(({ title }) => {
    if (totals.get(title) === 1) return null;
    const ordinal = (seen.get(title) ?? 0) + 1;
    seen.set(title, ordinal);
    return ordinal;
  });
}

/** The complete validated, ordered, and labelled model for one invocation. */
export function recordedRoutineOutputViews(results: RoutineResults | null | undefined, expected: RoutineIdentity | null | undefined): RoutineOutputView[] | null {
  const outputs = recordedRoutineOutputs(results, expected);
  return outputs ? labelRoutineOutputs(outputs) : null;
}

/** Split an already ordered list into the compact four and the remaining rows. */
export function splitCompactRoutineOutputs<T>(outputs: readonly T[]): CompactRoutineOutputs<T> {
  return {
    shown: outputs.slice(0, COMPACT_ROUTINE_OUTPUT_LIMIT),
    more: outputs.slice(COMPACT_ROUTINE_OUTPUT_LIMIT),
  };
}
