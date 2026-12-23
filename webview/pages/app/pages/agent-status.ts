/**
 * What an agent's card and page say about it at a glance, without DOM so it is unit-tested: its
 * state (working, scheduled with its next run, or ready) and what it spent. "Idle" read as
 * "switched off" on an agent with scheduled tasks (U2-08), and "$0" read as free for a model
 * whose price is unknown (U2-17).
 */
import type { Agent, AgentSpend, Task } from '../core/api';
import { nextRunLabel } from '../core/clock';
import { CONNECTIONS, CONNECTION_TOOLS, type Connection } from './agent-wizard-model';
import { money } from '../core/locale';

export function missingRequirements(agent: Agent, ready: Record<Connection, boolean>): Connection[] {
  return CONNECTIONS.filter((c) => !ready[c] && !(agent.machine && (c === 'web' || c === 'files')) && agent.tools.some((tool) => CONNECTION_TOOLS[c].includes(tool.split('__')[0]!)));
}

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

/**
 * What it spent this month, for the page's figure: an estimate marked "≈" when a model nobody
 * prices was counted at the high price budgets use (change `agent-computer-ux`) or a reply broke
 * off, unknown when a model's price is and no estimate was kept.
 */
export function spentValue(spend: AgentSpend | undefined): string {
  const cost = spend?.cost ?? 0;
  const estimate = spend?.estimatedCost ?? 0;
  if (estimate > 0) return `≈ ${money(cost + estimate)}`;
  const unknown = (spend?.unpricedTokens ?? 0) > 0;
  if (unknown && cost <= 0) return 'Cost unknown';
  // Some chats priced, some not: what is known, as a floor.
  return cost > 0 ? `${unknown ? '≥ ' : ''}${money(cost)}` : money(0, true);
}

/** The line under the spend when part of it is an estimate; empty otherwise. */
export function spendNote(spend: AgentSpend | undefined): string {
  return (spend?.estimatedCost ?? 0) > 0 ? 'Part of this is an estimate: replies that broke off, or a model with no known price, which its budget counts at a high price. Set prices under Settings → Models → Model prices.' : '';
}

/** The card's short spend line; empty when there is nothing to say. */
export function spendLabel(spend: AgentSpend | undefined, agent: Agent): string {
  if (!spend) return '';
  const total = spend.cost + (spend.estimatedCost ?? 0);
  if (total <= 0) return spend.unpricedTokens > 0 ? 'Cost unknown' : '';
  const shown = `${spend.estimatedCost > 0 ? '≈ ' : ''}${money(total)}`;
  return agent.monthlyBudget ? `${shown} of $${agent.monthlyBudget.toFixed(0)}` : `${shown} this month`;
}
