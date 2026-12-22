/**
 * Pure state for Today's on-demand recorded results.
 *
 * Only durable identity and UI keys live in a history entry. Output labels and
 * contents are deliberately read again after a visit is restored.
 */
import type { RoutineOutput } from '../core/generated/ipc';
import { labelRoutineOutputs, reportFirstRoutineOutputs, type RecordedIdentity, type RoutineOutputView } from './recorded-results-model';

/** The Activity fields needed to identify one routine, without using its live run. */
export interface TodayRoutineRow {
  source: string;
  agentId: string | null;
  taskId: string | null;
  conversationId: string | null;
  routineRunId?: string | null;
}

function present(value: unknown): value is string {
  return typeof value === 'string' && value.trim().length > 0;
}

/** Return the complete durable identity, or null for an ordinary/legacy row. */
export function todayRoutineIdentity(row: TodayRoutineRow): RecordedIdentity | null {
  if (row.source !== 'agent' && row.source !== 'scheduled') return null;
  const { agentId, taskId, conversationId, routineRunId } = row;
  if (!present(agentId) || !present(taskId) || !present(conversationId) || !present(routineRunId)) return null;
  return { agent: agentId, task: taskId, chat: conversationId, run: routineRunId };
}

/** A collision-safe key for the complete identity, never just the run or a title. */
export function todayRoutineIdentityKey(identity: RecordedIdentity): string {
  return JSON.stringify([identity.agent, identity.task, identity.chat, identity.run]);
}

export function sameTodayRoutineIdentity(a: RecordedIdentity | null | undefined, b: RecordedIdentity | null | undefined): boolean {
  return Boolean(a && b && todayRoutineIdentityKey(a) === todayRoutineIdentityKey(b));
}

/** Find one row by full identity; ambiguous duplicates never select another invocation. */
export function findTodayRoutineRow<T extends TodayRoutineRow>(rows: readonly T[], identity: RecordedIdentity | null | undefined): T | null {
  if (!identity) return null;
  const matches = rows.filter((row) => {
    const candidate = todayRoutineIdentity(row);
    return sameTodayRoutineIdentity(candidate, identity);
  });
  return matches.length === 1 ? matches[0]! : null;
}

export interface TodayResultReturnTarget {
  identity: RecordedIdentity;
  /** An output artifact/version, a row action, `row`, or a disclosure key. */
  resultKey: string;
}

export interface TodayResultsVisitState {
  /** The one invocation expanded in this history entry. */
  expanded: RecordedIdentity | null;
  /** The control to focus when this entry is returned to, if it was opened from. */
  returnTarget: TodayResultReturnTarget | null;
}

export function emptyTodayResultsVisit(): TodayResultsVisitState {
  return { expanded: null, returnTarget: null };
}

/** Expand one invocation, collapsing any different invocation from this visit. */
export function expandTodayResults(_state: TodayResultsVisitState, identity: RecordedIdentity): TodayResultsVisitState {
  return { expanded: { ...identity }, returnTarget: null };
}

export function collapseTodayResults(): TodayResultsVisitState {
  return emptyTodayResultsVisit();
}

/** Remember a return control only for the invocation currently expanded. */
export function rememberTodayResult(state: TodayResultsVisitState, identity: RecordedIdentity, resultKey: string): TodayResultsVisitState {
  if (!state.expanded || !sameTodayRoutineIdentity(state.expanded, identity)) return state;
  return { ...state, returnTarget: { identity: { ...identity }, resultKey } };
}

/** Remember an activation, expanding its invocation when Report or a row was used while collapsed. */
export function activateTodayResult(state: TodayResultsVisitState, identity: RecordedIdentity, resultKey: string): TodayResultsVisitState {
  return {
    expanded: sameTodayRoutineIdentity(state.expanded, identity) ? state.expanded : { ...identity },
    returnTarget: { identity: { ...identity }, resultKey },
  };
}

export function clearTodayResultReturn(state: TodayResultsVisitState): TodayResultsVisitState {
  return state.returnTarget ? { ...state, returnTarget: null } : state;
}

/** History entries own independent expansion and return-focus state. */
export class TodayResultsVisitStore {
  private states = new WeakMap<object, TodayResultsVisitState>();

  get(entry: object): TodayResultsVisitState {
    return this.states.get(entry) ?? emptyTodayResultsVisit();
  }

  set(entry: object, state: TodayResultsVisitState): void {
    this.states.set(entry, state);
  }
}

/** A read token invalidates older responses when identity, visit, or selection changes. */
export interface TodayResultReadToken {
  identityKey: string;
  visit: number;
  serial: number;
}

export class TodayResultReadTracker {
  private serial = 0;
  private active: TodayResultReadToken | null = null;

  begin(identity: RecordedIdentity, visit: number): TodayResultReadToken {
    const token = { identityKey: todayRoutineIdentityKey(identity), visit, serial: ++this.serial };
    this.active = token;
    return token;
  }

  isCurrent(token: TodayResultReadToken, identity: RecordedIdentity, visit: number): boolean {
    return this.active?.serial === token.serial && this.active.identityKey === token.identityKey && token.identityKey === todayRoutineIdentityKey(identity) && token.visit === visit;
  }

  finish(token: TodayResultReadToken): void {
    if (this.active?.serial === token.serial) this.active = null;
  }

  cancel(): void {
    this.serial += 1;
    this.active = null;
  }
}

/** Stable disclosure keys let redraws retain focus without using DOM position. */
export function todayToggleKeyForIdentityKey(identityKey: string): string {
  return `toggle:${identityKey}`;
}

export function todayLessKeyForIdentityKey(identityKey: string): string {
  return `less:${identityKey}`;
}

export function todayToggleKey(identity: RecordedIdentity): string {
  return todayToggleKeyForIdentityKey(todayRoutineIdentityKey(identity));
}

export function todayLessKey(identity: RecordedIdentity): string {
  return todayLessKeyForIdentityKey(todayRoutineIdentityKey(identity));
}

/**
 * Choose an exact focus key first, then a surviving disclosure or the row.
 * Available keys must come from the already matched invocation's row only.
 */
export function todayResultFocusKey(requested: string, available: readonly string[], toggleKey: string, lessKey: string): string | null {
  const keys = new Set(available);
  if (keys.has(requested)) return requested;
  if (keys.has(lessKey)) return lessKey;
  if (keys.has(toggleKey)) return toggleKey;
  return keys.has('row') ? 'row' : null;
}

/** Validate report evidence, put the report first, and label equal titles stably. */
export function todayRecordedOutputViews(outputs: readonly RoutineOutput[] | null): RoutineOutputView[] | null {
  if (!outputs) return null;
  const ordered = reportFirstRoutineOutputs(outputs);
  return ordered ? labelRoutineOutputs(ordered) : null;
}
