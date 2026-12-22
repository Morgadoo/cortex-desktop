/**
 * Pure model for the recorded invocations shown on an agent's page.
 *
 * The backend has already resolved each invocation and redacted private output
 * metadata. This module only joins those results to the visible chats by their
 * durable identity; it never uses gallery birth records, titles, live runs or
 * current agent settings to fill in missing evidence.
 */
import type { ConversationSummary, Invocation, RoutineResults } from '../core/generated/ipc';
import { recordedRoutineOutputViews, splitCompactRoutineOutputs, type CompactRoutineOutputs, type RoutineIdentity, type RoutineOutputView } from './recorded-results-model';

/** The agent page deliberately loads only this many visible chats. */
export const MAX_AGENT_RUN_CHATS = 12;

export type AgentRunChat = Pick<ConversationSummary, 'id' | 'confidential'>;

/** The starting values captured with one invocation, including its agentRun snapshot. */
export interface AgentRecordedRunStart {
  agentRun: Invocation['agentRun'];
  model: Invocation['model'];
  effort: Invocation['effort'];
  place: Invocation['place'];
}

/** One recorded invocation and its stable, ordered output labels. */
export interface AgentRecordedRun {
  /** Collision-safe durable key; it contains no title or live activity ID. */
  key: string;
  identity: RoutineIdentity;
  invocation: Invocation;
  start: AgentRecordedRunStart;
  outputs: RoutineOutputView[];
  compact: CompactRoutineOutputs<RoutineOutputView>;
}

/** The invocations belonging to one visible chat, in stable invocation order. */
export interface AgentRecordedChat {
  chatId: string;
  runs: AgentRecordedRun[];
}

function presentId(value: unknown): value is string {
  return typeof value === 'string' && value.trim().length > 0;
}

/** Read only the durable identity carried by a recorded invocation. */
export function agentRunIdentity(result: RoutineResults): RoutineIdentity | null {
  if (result.kind !== 'recorded') return null;
  const { invocation } = result;
  const agentId = invocation.agentRun.agentId;
  const taskId = invocation.agentRun.taskId;
  const runId = invocation.agentRun.runId;
  const chatId = invocation.chatId;
  if (!presentId(agentId) || !presentId(taskId) || !presentId(runId) || !presentId(chatId)) return null;
  return { agentId, taskId, runId, chatId };
}

/** A key for the complete identity, not just the run ID. */
export function agentRecordedRunKey(identity: RoutineIdentity): string {
  return JSON.stringify([identity.agentId, identity.taskId, identity.runId, identity.chatId]);
}

function compareText(a: string, b: string): number {
  return a < b ? -1 : a > b ? 1 : 0;
}

function startedAt(run: AgentRecordedRun): number {
  return Date.parse(run.invocation.agentRun.startedAt) || 0;
}

/** Newest invocation first, with durable IDs as a deterministic tie-breaker. */
function compareRecordedRuns(a: AgentRecordedRun, b: AgentRecordedRun): number {
  return (
    startedAt(b) - startedAt(a) ||
    compareText(a.identity.agentId, b.identity.agentId) ||
    compareText(a.identity.taskId, b.identity.taskId) ||
    compareText(a.identity.runId, b.identity.runId) ||
    compareText(a.identity.chatId, b.identity.chatId)
  );
}

/**
 * Join complete recorded results to the allowed visible chats.
 *
 * Confidential chats, unavailable results, legacy invocations without a task,
 * other agents, and chats outside the bounded visible set are ignored. If the
 * same full identity arrives more than once, it is treated as contradictory
 * metadata and omitted rather than choosing one copy arbitrarily.
 */
export function recordedAgentRuns(agentId: string, chats: readonly AgentRunChat[], results: readonly RoutineResults[]): AgentRecordedRun[] {
  const visible = chats.slice(0, MAX_AGENT_RUN_CHATS);
  const allowed = new Map(visible.map((chat) => [chat.id, chat]));
  const candidates = new Map<string, { result: Extract<RoutineResults, { kind: 'recorded' }>; identity: RoutineIdentity; invalid: boolean }>();

  for (const result of results) {
    if (result.kind !== 'recorded') continue;
    const identity = agentRunIdentity(result);
    if (!identity || identity.agentId !== agentId) continue;
    const chat = allowed.get(identity.chatId);
    // Do not even label outputs for a confidential chat.
    if (!chat || chat.confidential) continue;
    const key = agentRecordedRunKey(identity);
    const previous = candidates.get(key);
    if (previous) previous.invalid = true;
    else candidates.set(key, { result, identity, invalid: false });
  }

  const runs: AgentRecordedRun[] = [];
  for (const candidate of candidates.values()) {
    if (candidate.invalid) continue;
    const { result, identity } = candidate;
    const outputs = recordedRoutineOutputViews(result, identity);
    // A missing/ambiguous report is unavailable; never substitute another
    // invocation or an ordinary gallery artifact.
    if (!outputs) continue;
    const { invocation } = result;
    runs.push({
      key: agentRecordedRunKey(identity),
      identity,
      invocation,
      start: {
        agentRun: invocation.agentRun,
        model: invocation.model,
        effort: invocation.effort,
        place: invocation.place,
      },
      outputs,
      compact: splitCompactRoutineOutputs(outputs),
    });
  }
  return runs.sort(compareRecordedRuns);
}

/** Group the joined invocations by chat while retaining every visible chat row. */
export function groupRecordedAgentRuns(agentId: string, chats: readonly AgentRunChat[], results: readonly RoutineResults[]): AgentRecordedChat[] {
  const visible = chats.slice(0, MAX_AGENT_RUN_CHATS);
  const runs = recordedAgentRuns(agentId, visible, results);
  return visible.map((chat) => ({ chatId: chat.id, runs: runs.filter((run) => run.identity.chatId === chat.id) }));
}

/** The control to restore when this agent history entry is returned to. */
export interface AgentRecordedReturnTarget {
  runKey: string;
  chatId: string;
  /** An output artifact/version or the run's disclosure key. */
  resultKey: string;
}

/** Expansion is per history entry, not per agent name or DOM position. */
export interface AgentRecordedVisitState {
  expanded: string[];
  returnTarget: AgentRecordedReturnTarget | null;
}

export function emptyAgentRecordedVisit(): AgentRecordedVisitState {
  return { expanded: [], returnTarget: null };
}

export class AgentRecordedVisitStore {
  private states = new WeakMap<object, AgentRecordedVisitState>();

  get(entry: object): AgentRecordedVisitState {
    return this.states.get(entry) ?? emptyAgentRecordedVisit();
  }

  set(entry: object, state: AgentRecordedVisitState): void {
    this.states.set(entry, state);
  }
}

export function toggleAgentRecordedRun(state: AgentRecordedVisitState, runKey: string): AgentRecordedVisitState {
  const expanded = state.expanded.includes(runKey) ? state.expanded.filter((key) => key !== runKey) : [...state.expanded, runKey];
  return { expanded, returnTarget: null };
}

/** Save the exact control without expanding a compact bar just because an output opened. */
export function rememberAgentRecordedActivation(state: AgentRecordedVisitState, runKey: string, chatId: string, resultKey: string): AgentRecordedVisitState {
  return { ...state, returnTarget: { runKey, chatId, resultKey } };
}

export function clearAgentRecordedReturn(state: AgentRecordedVisitState): AgentRecordedVisitState {
  return state.returnTarget ? { ...state, returnTarget: null } : state;
}

export function agentRecordedToggleKey(runKey: string): string {
  return `${runKey}:more`;
}

/** Use the requested control, then its disclosure; never borrow another run's button. */
export function agentRecordedFocusKey(requested: string, available: readonly string[], toggleKey: string): string | null {
  const keys = new Set(available);
  if (keys.has(requested)) return requested;
  return keys.has(toggleKey) ? toggleKey : null;
}
