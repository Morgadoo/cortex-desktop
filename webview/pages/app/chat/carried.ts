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

/** Something in a message: a text, or a document that the app fills in by its ids. */
interface Piece {
  text: string;
  document?: { libraryId: string; documentId: string };
  from?: Source;
}

/** What a piece is counted by: its text, or the document that it stands for. */
const identity = ({ text, document }: Piece): string => (document ? `document ${document.libraryId} ${document.documentId}` : text);

/** The pieces of a message that did not come from the person. A file of theirs says nothing. */
export const carriedBy = (files: Piece[]): Carried[] => files.flatMap((file) => (file.from ? [{ text: identity(file), chats: file.from.chats ?? [], outside: file.from.outside ?? false }] : []));

/** A piece that one of the app's own buttons attaches, with its name for the person. */
interface Attached extends Piece {
  name: string;
}

/** Adds `added` to `list`. One with a source that is there already stays once, with the names and the sources of both. */
export function attachOnce<T extends Attached>(list: T[], added: T): void {
  const same = added.from && list.find((file) => file.from && identity(file) === identity(added));
  if (!same?.from || !added.from) return void list.push(added);
  if (!same.name.split(' · ').includes(added.name)) same.name += ` · ${added.name}`;
  const chats = [...new Set([...(same.from.chats ?? []), ...(added.from.chats ?? [])])];
  same.from = { chats, outside: Boolean(same.from.outside || added.from.outside) };
}
