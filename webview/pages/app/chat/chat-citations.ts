/**
 * Citations of project chats in an answer: `search_project` gives each result a tag like
 * `[chat:1a2b3c4d#4]` (the chat's id, or its first characters, and a message index), the answer
 * repeats it, and the reader clicks it to open that chat at that message. The logic lives here,
 * without the page, so it is tested in Node; `turn-actions.ts` wires it to the transcript.
 */
import type { Part } from '../core/api';

/** A chat citation in text: the chat id (or its first 8+ characters) and the message index. */
export const CHAT_CITE = /\[chat:([0-9a-f][0-9a-f-]{7,35})#(\d{1,6})\]/g;

/** What `search_project` said about a chat: its full id, title and the text it found. */
export interface CitedChat {
  id: string;
  title: string;
  text: string;
}

/** Where a citation points once resolved. */
export interface CitationTarget {
  id: string;
  title: string;
  message: number;
}

/** The chats the `search_project` calls of a turn found, by id; the first text found is kept. */
export function citedChats(parts: Part[]): Map<string, CitedChat> {
  const found = new Map<string, CitedChat>();
  for (const part of parts) {
    if (part.kind !== 'tool' || part.name !== 'search_project' || !part.output) continue;
    try {
      const value = JSON.parse(part.output) as { results?: { chat?: string; title?: string; text?: string }[] };
      for (const r of value.results ?? []) {
        if (r.chat && !found.has(r.chat)) found.set(r.chat, { id: r.chat, title: r.title ?? '', text: r.text ?? '' });
      }
    } catch {
      // Not JSON (an error message): nothing found by this call.
    }
  }
  return found;
}

/**
 * The chat a cited id or id prefix names: first among what the turn's searches found, then
 * among the sidebar's rows. Nothing when no chat or more than one starts with it.
 */
export function resolveChat(prefix: string, message: number, known: Map<string, CitedChat>, rows: { id: string; title: string }[]): CitationTarget | null {
  for (const list of [[...known.values()], rows]) {
    const matches = list.filter((c) => c.id.startsWith(prefix));
    if (matches.length === 1) return { id: matches[0]!.id, title: matches[0]!.title, message };
    if (matches.length > 1) return null;
  }
  return null;
}

/**
 * The turn that shows message `message`, given the turns' indexes in order. A turn's index is
 * its last message (an answer folds in its tool results and follow-up messages), so it is the
 * first turn whose index is not below the message's. Null past the last turn.
 */
export function turnFor(message: number, turnIndexes: number[]): number | null {
  for (const index of turnIndexes) if (index >= message) return index;
  return null;
}

/** What opening a citation needs from the page; tests pass fakes. */
export interface OpenDeps {
  /** Shows the chat. */
  open: (id: string) => void;
  /** The indexes of the turns on screen, in order; empty while the chat is still loading. */
  turnIndexes: (id: string) => number[];
  /** Scrolls to the turn with this index and flashes it. */
  scrollTo: (index: number) => void;
  /** Runs `fn` later (setTimeout in the page). */
  later: (fn: () => void, ms: number) => void;
}

/**
 * Opens the cited chat and, once its turns are on screen, scrolls to the one holding the
 * message. Gives up after about three seconds, leaving the chat open.
 */
export function openCitation(target: CitationTarget, deps: OpenDeps, tries = 30) {
  deps.open(target.id);
  let left = tries;
  const attempt = () => {
    const indexes = deps.turnIndexes(target.id);
    if (indexes.length) {
      // An index past the end (a citation the model got wrong) shows the chat's end.
      deps.scrollTo(turnFor(target.message, indexes) ?? indexes[indexes.length - 1]!);
      return;
    }
    if (--left > 0) deps.later(attempt, 100);
  };
  deps.later(attempt, 150);
}
