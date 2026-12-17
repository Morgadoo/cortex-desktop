/**
 * Which approval requests a view may show, and which wait in other conversations. A request
 * belongs to the conversation whose turn asked (`conversation_id`), so a card is drawn only in
 * its own chat; the others get a pointer to it. Requests of no conversation (a call outside any
 * chat) show in any view, as before. The backend checks the same rule when the answer arrives.
 *
 * No DOM here: the tests import it.
 */

/**
 * The conversation prefix of a mini app's requests (`app:<id>`, R6.10): an app is not a chat, so
 * no chat view draws them or points to them; `canvas/app-approvals.ts` shows them.
 */
export const APP_SCOPE = 'app:';

/** What this module reads of a request. */
export interface ScopedRequest {
  request_id: string;
  conversation_id: string | null;
}

/**
 * The requests a view of `conversationId` (null: a view of no conversation) may draw, in order.
 * `unowned` adds those of no conversation; a view showing several conversations draws those once,
 * apart from its columns.
 */
export function approvalsFor<R extends ScopedRequest>(all: readonly R[], conversationId: string | null, unowned = true): R[] {
  return all.filter((r) => (unowned && r.conversation_id === null) || (r.conversation_id !== null && r.conversation_id === conversationId));
}

/** The other conversations with a request waiting, in the order they asked, each once. */
export function waitingElsewhere(all: readonly ScopedRequest[], conversationId: string | null): string[] {
  const out: string[] = [];
  for (const r of all) if (r.conversation_id !== null && r.conversation_id !== conversationId && !r.conversation_id.startsWith(APP_SCOPE) && !out.includes(r.conversation_id)) out.push(r.conversation_id);
  return out;
}

/** Whether `conversationId` has a request waiting for the user. */
export function isWaiting(all: readonly ScopedRequest[], conversationId: string): boolean {
  return all.some((r) => r.conversation_id === conversationId);
}
