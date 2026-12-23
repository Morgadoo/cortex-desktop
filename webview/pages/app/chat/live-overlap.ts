/**
 * The stored turns to draw above a live reply. The backend saves the conversation after each step
 * of a turn, and keeps what a failed one had done, so the stored copy has steps the live view
 * draws from the stream. Each is drawn once: the messages from the one the turn began at, as the
 * engine says (`submitted`), are the live view's while it is on screen, and everything before them
 * is the transcript's.
 */
import type { Turn } from '../core/generated/ipc';

/** `turns` without what message `from` and the ones after it added; all of them without a `from`. */
export function settledTurns<T extends Pick<Turn, 'index' | 'parts' | 'at'>>(turns: T[], from: number | undefined): T[] {
  if (from === undefined || !turns.some((t) => t.index >= from)) return turns;
  return turns.flatMap((turn) => {
    if (turn.index < from) return [turn];
    // A reply that went on after a failure or a stop is one stored turn: what it had said stays.
    const before = turn.at?.filter((message) => message < from).length ?? 0;
    return before ? [{ ...turn, parts: turn.parts.slice(0, before), at: turn.at!.slice(0, before), index: from - 1 }] : [];
  });
}
