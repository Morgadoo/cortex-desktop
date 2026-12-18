/** The agents in state: loading them, pinning them, and how an agent's name and avatar show. */
import { api, type Agent } from '../core/api';
import { h } from '../ui/h';
import { changed, state } from '../core/state';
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
  return plural(tasks, { one: 'It also deletes its scheduled task.', other: 'It also deletes its {0} scheduled tasks.' });
}
