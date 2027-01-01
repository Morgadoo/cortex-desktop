/** Which message an action is about: a sync or another window can have changed the chat since it was drawn. */
import type { Shown, Turn } from '../core/generated/ipc';
import { state } from '../core/state';
import { composer } from './composer/current';
import { viewCache } from './views';

/** `CHAT_CHANGED` of the program. */
export const CHAT_CHANGED = 'Nothing was done: this chat has changed. It is shown again.';
export const asShown = ({ index, time, parts }: Turn): Shown => ({ index, time, text: parts.flatMap((p) => (p.kind === 'text' ? p.text : [])).join(' ') });

/** The stored messages behind the numbers drawn, each once: what is drawn above a failed reply has a number of its own, inside the message. */
export const storedFor = (turns: Turn[], drawn: number[]): Shown[] => [...new Set(drawn.map((n) => turns.find((t) => t.index >= n)))].flatMap((t) => (t ? asShown(t) : []));

/** Passes a failure on. If the chat has changed it is loaded again, and what was `typed` in it goes to its message box. */
export const onShown = <T>(pending: Promise<T>, id = '', typed = ''): Promise<T> =>
  pending.catch(async (e) => {
    if (e === CHAT_CHANGED && typed) composer.putBack(id, typed);
    if (e === CHAT_CHANGED) await viewCache.chat?.refresh(false);
    throw e;
  });

/** `onShown` for a deletion in chat `id`. A failed reply stays on screen from memory: once something was deleted, the saved chat says what is left of it. */
export const onDeleted = async <T>(pending: Promise<T>, id: string): Promise<T> => {
  const done = await onShown(pending);
  if (state.live.get(id)?.error) state.live.delete(id);
  return done;
};
