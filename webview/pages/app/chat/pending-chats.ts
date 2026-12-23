/**
 * New chats while their first message is on its way. The engine stores a chat only once it has
 * chosen the model and prepared the turn, which can take a while with a slow model; until then
 * the sidebar and the header show it from here. No window code: the tests import it.
 */
import type { ConversationSummary } from '../core/generated/ipc';

/**
 * The title the engine will give the chat first (`turn/engine/titles.rs`): the message's first
 * line, without what the composer adds to say how to answer.
 */
export function firstTitle(text: string): string {
  let rest = text.replace(/\n*<attachment name="[^"]*">[\s\S]*?<\/attachment>/g, '').trimStart();
  for (let before = ''; before !== rest; ) {
    before = rest;
    rest = rest.replace(/^(?:Use a canvas for this\.|Use the "[^"]+" skill\.|Create [^\n]* with generate_image \([^\n]*\n\n|(?:> .*(?:\n|$))+)/, '').trimStart();
  }
  const line = [...(rest.split('\n')[0] ?? '').trim()];
  return line.length > 48 ? `${line.slice(0, 47).join('').trimEnd()}…` : line.join('');
}

export interface NewChat {
  id: string;
  text: string;
  projectId: string | null;
  workdir: string | null;
  agentId: string | null;
  model: string | null;
}

/** The row such a chat has in the lists. */
export function pendingChat(chat: NewChat, now = new Date()): ConversationSummary {
  const at = now.toISOString();
  return {
    id: chat.id,
    title: firstTitle(chat.text),
    projectId: chat.projectId,
    workdir: chat.workdir,
    agentId: chat.agentId,
    model: chat.model,
    taskId: null,
    codeTaskId: null,
    archived: false,
    unread: false,
    pinned: false,
    confidential: false,
    shareWithProject: false,
    tags: [],
    bookmarks: [],
    preview: '',
    createdAt: at,
    updatedAt: at,
    tokens: 0,
    cost: 0,
    estimatedCost: 0,
  };
}

const pending = new Map<string, ConversationSummary>();

export function addPending(chat: NewChat) {
  pending.set(chat.id, pendingChat(chat));
}

/** The message was not taken: true when its chat was still only here. */
export function dropPending(id: string): boolean {
  return pending.delete(id);
}

/** `stored` with the chats that are not in it yet, newest first. A stored one is no longer pending. */
export function withPending(stored: ConversationSummary[]): ConversationSummary[] {
  for (const c of stored) pending.delete(c.id);
  return pending.size ? [...[...pending.values()].reverse(), ...stored] : stored;
}
