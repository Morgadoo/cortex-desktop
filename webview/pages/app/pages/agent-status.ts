/**
 * What an agent's card and page say about it at a glance, without DOM so it is unit-tested: its
 * state (working, scheduled with its next run, or ready) and what it spent. "Idle" read as
 * "switched off" on an agent with scheduled tasks (U2-08), and "$0" read as free for a model
 * whose price is unknown (U2-17).
 */
import type { Agent, AgentSpend, Task } from '../core/api';
import { nextRunLabel } from '../core/clock';

export interface AgentState {
  kind: 'working' | 'scheduled' | 'ready';
  /** "Today at 09:00" and the like, for a scheduled agent with a timed next run. */
  next: string | null;
}

/** The state of `agent`, given whether one of its chats is working now and the scheduled tasks. */
export function agentState(agent: Agent, busy: boolean, tasks: readonly Task[], now = new Date()): AgentState {
  if (busy) return { kind: 'working', next: null };
  const mine = tasks.filter((t) => t.agentId === agent.id && t.enabled);
  if (!mine.length) return { kind: 'ready', next: null };
  const soonest = mine
    .map((t) => t.nextRun)
    .filter((at): at is string => Boolean(at))
    .sort()[0];
  return { kind: 'scheduled', next: soonest ? nextRunLabel(soonest, now) : null };
}

/** The label of each state. */
export const STATE_LABEL: Record<AgentState['kind'], string> = {
  working: 'Working',
  scheduled: 'Scheduled',
  ready: 'Ready',
};

/** What it spent this month, for the page's figure: unknown when a model's price is. */
export function spentValue(spend: AgentSpend | undefined): string {
  const cost = spend?.cost ?? 0;
  const unknown = (spend?.unpricedTokens ?? 0) > 0;
  if (unknown && cost <= 0) return 'Cost unknown';
  // Some chats priced, some not: what is known, as a floor.
  return cost > 0 ? `${unknown ? '≥ ' : ''}$${cost.toFixed(2)}` : '$0';
}

/** The card's short spend line; empty when there is nothing to say. */
export function spendLabel(spend: AgentSpend | undefined, agent: Agent): string {
  if (!spend) return '';
  if (spend.cost <= 0) return spend.unpricedTokens > 0 ? 'Cost unknown' : '';
  return agent.monthlyBudget ? `$${spend.cost.toFixed(2)} of $${agent.monthlyBudget.toFixed(0)}` : `$${spend.cost.toFixed(2)} this month`;
}
