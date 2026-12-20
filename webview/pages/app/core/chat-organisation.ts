/** Filters are independent of assignments. Undefined means all; null means unassigned. */
import type { ConversationSummary, ChatGroups, GroupEdit } from './generated/ipc';
import { localDay } from './tasks';

export function chatDays(chats: ConversationSummary[]) {
  const days = new Map<string, ConversationSummary[]>();
  for (const chat of chats.slice().sort((a, b) => Date.parse(b.updatedAt) - Date.parse(a.updatedAt))) {
    const day = localDay(new Date(chat.updatedAt));
    if (!days.has(day)) days.set(day, []);
    days.get(day)!.push(chat);
  }
  return days;
}

export function chatIcon(chat: ConversationSummary) {
  return chat.workdir ? 'code' : chat.taskId ? 'clock' : chat.pinned ? 'pin' : 'chat';
}
export type Scope = string | null | undefined;
export function newProjectName(input: string, projects: { name: string }[], filtering: boolean) {
  const name = input.trim();
  return filtering || projects.some((p) => p.name.trim().toLowerCase() === name.toLowerCase()) ? '' : name;
}
export type Status = 'all' | 'unread' | 'pinned' | 'runs' | 'archived';
export type Layout = 'list' | 'cards';
export function sidebarChat(c: ConversationSummary, project: Scope) {
  return !c.archived && !c.agentId && !c.workdir && (project === undefined || c.projectId === project);
}
export function matches(c: ConversationSummary, project: Scope, query: string, group: Scope, membership: Record<string, string | undefined>) {
  const owner = c.projectId ?? c.runStart?.attribution?.projectId ?? null;
  return (project === undefined || owner === project) && (group === undefined || (membership[c.id] ?? null) === group) && (!query || c.title.toLowerCase().includes(query) || c.tags.some((t) => t.toLowerCase().includes(query)));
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

/** Each Back/Forward entry keeps its own list position and filters. */
export const chatHistory = new WeakMap<object, { project: Scope; group?: Scope; query: string; layout: Layout; status: Status; scroll: number; id: string }>();

export function groupDrop(chat: string, from: string | null, to: string | null, data: ChatGroups): GroupEdit | null {
  if (from === to || (data.membership[chat] ?? null) !== from || (to !== null && !data.groups.some((g) => g.id === to))) return null;
  return { kind: 'move', chat, from, to };
}
export function neighbour(before: string[], after: string[], chat: string) {
  if (after.includes(chat)) return chat;
  return after[Math.min(before.indexOf(chat), after.length - 1)] ?? '';
}
