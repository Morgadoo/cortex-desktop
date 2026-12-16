/**
 * What a project chat uses from its project (roadmap R4.3, R4's "Feito quando": "O topo do chat diz
 * o que está a usar"): the items of the chat's "Using:" line, from what the backend says the next
 * turn's prompt takes (`chat_project_context`). Each item is translated alone and shown as its own
 * chip, so no sentence is built from pieces. No DOM here, so it is unit-tested.
 */
import type { ContextInUse } from './api';
import { plural } from './plural';

/** One item of the line, and what choosing it in the details opens. */
export interface InUseItem {
  kind: 'instructions' | 'decisions' | 'notebook' | 'chats';
  label: string;
}

/** The items of the "Using:" line in order: instructions, decisions in force, notebook, the other chats. Empty when the chat uses nothing from its project. */
export function inUseItems(used: ContextInUse | null | undefined): InUseItem[] {
  if (!used) return [];
  const items: InUseItem[] = [];
  if (used.instructions) items.push({ kind: 'instructions', label: 'Instructions' });
  if (used.decisions) items.push({ kind: 'decisions', label: plural(used.decisions, { one: '{0} decision', other: '{0} decisions' }) });
  if (used.notebook) items.push({ kind: 'notebook', label: 'Notebook' });
  if (used.chats.length) items.push({ kind: 'chats', label: plural(used.chats.length, { one: '{0} chat', other: '{0} chats' }) });
  return items;
}

/** The line as one string, for a tooltip and the tests: "Using: Instructions + Notebook + 2 chats". */
export function inUseText(used: ContextInUse | null | undefined): string {
  const items = inUseItems(used);
  return items.length ? `Using: ${items.map((i) => i.label).join(' + ')}` : ''; // i18n-ok: tests and logs only; the page draws each item as its own chip
}

/** What the details say about chats that were not used: those that did not fit. */
export function leftOutNote(used: ContextInUse): string | null {
  return used.chatsLeftOut > 0 ? plural(used.chatsLeftOut, { one: '{0} more chat did not fit in this chat’s context.', other: '{0} more chats did not fit in this chat’s context.' }) : null;
}
