/** Filters are independent of assignments. Undefined means all; null means unassigned. */
import type { ConversationSummary } from './generated/ipc';
export type Scope = string | null | undefined;
export type Status = 'all' | 'unread' | 'pinned' | 'runs' | 'archived';
export type Layout = 'list' | 'cards';
export function sidebarChat(c: ConversationSummary, project: Scope) {
  return !c.archived && !c.agentId && !c.workdir && (project === undefined || c.projectId === project);
}
export function matches(c: ConversationSummary, project: Scope, query: string, group: Scope, membership: Record<string, string | undefined>) {
  return (project === undefined || c.projectId === project) && (group === undefined || (membership[c.id] ?? null) === group) && (!query || c.title.toLowerCase().includes(query) || c.tags.some((t) => t.toLowerCase().includes(query)));
}
/** The chats a status tab shows. Pure, for the check script. */
export function inStatus(c: Pick<ConversationSummary, 'archived' | 'unread' | 'pinned' | 'taskId'>, status: Status): boolean {
  if (status === 'archived') return c.archived;
  if (c.archived) return false;
  if (status === 'unread') return c.unread;
  if (status === 'pinned') return c.pinned;
  if (status === 'runs') return Boolean(c.taskId);
  return true;
}
