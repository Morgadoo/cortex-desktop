/**
 * Where the text comes from that the app's own buttons put in a message: another chat, or a page
 * that others wrote. It goes with the message, so that the chat that gets the text counts as having
 * read what it came from.
 */
export interface Source {
  chats?: string[];
  outside?: boolean;
}

/** A text of a message with its source. The engine counts each text once, whatever is written around it. */
export interface Carried {
  text: string;
  chats: string[];
  outside: boolean;
}

/** The texts of a message with `files` that did not come from the person. A file of theirs says nothing. */
export const carriedBy = (files: { text: string; from?: Source }[]): Carried[] => files.flatMap(({ text, from }) => (from ? [{ text, chats: from.chats ?? [], outside: from.outside ?? false }] : []));

/** A text that one of the app's own buttons attaches, with its name for the person. */
interface Attached {
  name: string;
  text: string;
  from?: Source;
}

/** Adds a text to `list`. One that is there already stays once, with the names and the sources of both. */
export function attachOnce<T extends Attached>(list: T[], added: T & { from: Source }): void {
  const same = list.find((file) => file.from && file.text === added.text);
  if (!same?.from) return void list.push(added);
  if (!same.name.split(' · ').includes(added.name)) same.name += ` · ${added.name}`;
  const chats = [...new Set([...(same.from.chats ?? []), ...(added.from.chats ?? [])])];
  same.from = { chats, outside: Boolean(same.from.outside || added.from.outside) };
}

/** Where search results come from: a library can mirror a shared folder, and a knowledge page is the person's. */
export const searchSource = (cards: { kind: string; target: string }[]): Source => ({
  chats: cards.filter((card) => card.kind === 'chat').map((card) => card.target),
  outside: cards.some((card) => card.kind === 'web' || card.kind === 'library'),
});
