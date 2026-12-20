/** The agents in state: loading them, pinning them, and how an agent's name and avatar show. */
import { api, type Agent } from '../core/api';
import { h } from '../ui/h';
import { changed, navigate, state } from '../core/state';
import { json } from '../core/prefs';
import { plural } from '../core/plural';
import { avatarText } from '../ui/avatar-text';

/** Reloads the agents, and the scheduled tasks their cards say "Scheduled" from (U2-02). */
export async function reloadAgents() {
  const [agents, tasks] = await Promise.all([api.agents(), api.tasks().catch(() => state.scheduledTasks)]);
  state.agents = agents;
  state.scheduledTasks = tasks;
  changed();
}

/** Agents pinned to the sidebar's Pinned section (LibreChat's pinned agents), on this device. */
const pinned = json<string[]>('cortex.pinnedAgents', () => []);

export function pinnedAgents(): string[] {
  return pinned.get();
}

export function togglePinnedAgent(id: string) {
  const all = pinnedAgents();
  const next = all.includes(id) ? all.filter((a) => a !== id) : [...all, id];
  pinned.set(next);
}

/** An agent's name with its title next to it, as a muted label: `João  3D Artist`. */
export function agentName(agent: Agent): (string | HTMLElement)[] {
  const title = agent.title?.trim();
  // Names and titles are the user's: the interface translation leaves them alone.
  const name = h('span', { class: 'agent-name' }, agent.name);
  return title ? [name, h('span', { class: 'agent-role' }, title)] : [name];
}
export function avatar(agent: Agent, size: 'small' | 'large' = 'small'): HTMLElement {
  return h('span', { class: `agent-avatar ${size}` }, avatarText(agent.avatar, agent.name));
}

/** What deleting an agent also deletes: the scheduled tasks that run as it. */
export function agentTasksNote(tasks: number): string {
  return plural(tasks, { one: 'It also deletes its routine.', other: 'It also deletes its {0} routines.' });
}

/**
 * The organization as a chart: each manager above the agents who report to it, joined by lines,
 * every agent with its title. Only agents in an organization (with a manager or reports) appear;
 * null when there is none.
 */
export function orgChart(agents: Agent[], drop?: typeof import('./agent-files').agentDrop): HTMLElement | null {
  const ids = new Set(agents.map((a) => a.id));
  const reports = (id: string) => agents.filter((a) => a.reportsTo === id).sort((a, b) => a.createdAt.localeCompare(b.createdAt));
  const roots = agents.filter((a) => (!a.reportsTo || !ids.has(a.reportsTo)) && reports(a.id).length > 0).sort((a, b) => a.createdAt.localeCompare(b.createdAt));
  if (!roots.length) return null;
  const seen = new Set<string>();
  const node = (agent: Agent): HTMLElement => {
    seen.add(agent.id);
    const busy = state.conversations.some((c) => c.agentId === agent.id && state.live.has(c.id) && !state.live.get(c.id)?.error);
    const team = reports(agent.id).filter((a) => !seen.has(a.id));
    return h(
      'li',
      {},
      h(
        'button',
        { type: 'button', class: `org-node${busy ? ' busy' : ''}`, title: agent.description || agent.name, on: { ...drop?.(agent.id), click: () => navigate({ kind: 'agent', id: agent.id }) } },
        avatar(agent),
        h('span', { class: 'org-node-text' }, h('strong', {}, agent.name), agent.title?.trim() ? h('small', {}, agent.title.trim()) : null)
      ),
      team.length ? h('ul', {}, team.map(node)) : null
    );
  };
  return h('ul', { class: 'org-tree' }, roots.map(node));
}
