/**
 * Where the text comes from that the app's own buttons put in a message: another chat, or a page
 * that others wrote. It goes with the message, so that the chat that gets the text counts as having
 * read what it came from.
 */
export interface Source {
  chats?: string[];
  outside?: boolean;
}

/** What a message with `files` says of where they come from. A file of the person's says nothing. */
export function sourcesOf(files: { from?: Source }[]): { fromChats: string[]; fromOutside: boolean } {
  const from = files.flatMap((file) => file.from ?? []);
  return { fromChats: [...new Set(from.flatMap((source) => source.chats ?? []))], fromOutside: from.some((source) => source.outside) };
}

/** Where search results come from: a library can mirror a shared folder, and a knowledge page is the person's. */
export const searchSource = (cards: { kind: string; target: string }[]): Source => ({
  chats: cards.filter((card) => card.kind === 'chat').map((card) => card.target),
  outside: cards.some((card) => card.kind === 'web' || card.kind === 'library'),
});
