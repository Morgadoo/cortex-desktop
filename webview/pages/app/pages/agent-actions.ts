import type { Agent } from '../core/api';
import { reported } from '../core/call';

export async function newAgent(...args: Parameters<typeof import('./agents').newAgent>) {
  const { newAgent } = await reported(import('./agents'));
  return newAgent(...args);
}

export async function editAgent(...args: Parameters<typeof import('./agents').editAgent>) {
  const { editAgent } = await reported(import('./agents'));
  return editAgent(...args);
}

/** Agents as an organization chart reads: each manager followed by the agents under it. */
export function orgOrder(agents: Agent[]): Agent[] {
  const ids = new Set(agents.map((a) => a.id));
  const under = (id: string | null) => agents.filter((a) => (id === null ? !a.reportsTo || !ids.has(a.reportsTo) : a.reportsTo === id)).sort((a, b) => a.createdAt.localeCompare(b.createdAt));
  const out: Agent[] = [];
  const seen = new Set<string>();
  const walk = (list: Agent[]) => {
    for (const a of list) {
      if (seen.has(a.id)) continue;
      seen.add(a.id);
      out.push(a);
      walk(under(a.id));
    }
  };
  walk(under(null));
  // Anything left (a loop in a hand-edited file) still shows.
  return out.concat(agents.filter((a) => !seen.has(a.id)));
}
