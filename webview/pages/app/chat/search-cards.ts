/** The results of "Search everything", and what a new chat gets of them. */
import type { Attachment, RefTag } from './composer/composer';

/** What the backend says about a search or its results (`search_all.rs`), listed so it is translated. */
export const SEARCH_SAYS = ['The web was not searched: this search refers to something confidential, which stays on this computer.', 'One of these results is no longer there or cannot be read. Search again.'];

/** What a result stands for, by id; the app finds its text again. */
export type Source = { kind: 'library'; library: string; document: string; passage: number } | { kind: 'knowledge'; id: string } | { kind: 'chat'; id: string } | { kind: 'web'; url: string };

export type Card = Source & { title: string; place: string; snippet: string };

/** `card` without its text: what an answer is asked with. */
export function sourceOf(card: Card): Source {
  if (card.kind === 'library') return { kind: card.kind, library: card.library, document: card.document, passage: card.passage };
  return card.kind === 'web' ? { kind: card.kind, url: card.url } : { kind: card.kind, id: card.id };
}

/**
 * The attachments for a question about `cards`. A document and a chat go by reference, which the app
 * fills in for each request as their classification allows; a page and a web result, which have none, as text.
 * A library can mirror a shared folder, so its documents count as written by others, as the web does; a page is the
 * person's, and the app knows what the chats it fills in had read.
 */
export function attachmentsOf(cards: Card[], query: string): Attachment[] {
  const out = new Map<string, Attachment>();
  const texts: string[] = [];
  for (const c of cards) {
    if (c.kind === 'library') out.set(c.document, { name: c.title, text: '', document: { libraryId: c.library, documentId: c.document }, from: { outside: true } });
    else if (c.kind === 'chat') out.set(c.id, { name: `Chat: ${c.title}`, text: '', ref: { tag: 'chat' as RefTag, id: c.id, title: c.title } });
    else texts.push(`[${texts.length + 1}] ${c.title} (${c.kind === 'web' ? `Web: ${c.place}, ${c.url}` : 'Knowledge'})\n${c.snippet}`);
  }
  const from = { outside: cards.some((c) => c.kind === 'web') };
  const found = texts.length ? [{ name: `Search results for “${query}” (${texts.length})`, text: texts.join('\n\n'), from }] : [];
  return [...out.values(), ...found];
}
