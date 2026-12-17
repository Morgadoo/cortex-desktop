/**
 * The stored turns to draw above a live reply. The backend saves the conversation after each
 * step of a turn, so a chat opened (or opened again) while its turn runs loads that turn's
 * steps too, and the live view draws the same steps from the stream: the agent's messages
 * showed twice. While the turn is live, its stored steps, the assistant turns after the last
 * message of the user, are left to the live view; once it ends, the stored ones come back.
 */
import type { Turn } from '../core/generated/ipc';

/**
 * `turns` without the running turn's saved steps when `live` (the chat has a live reply and the
 * stored copy was read while it ran); otherwise `turns` as they are. Always a prefix of `turns`,
 * so indexes into it stay valid.
 */
export function settledTurns<T extends Pick<Turn, 'role'>>(turns: T[], live: boolean): T[] {
  if (!live) return turns;
  let end = turns.length;
  while (end > 0 && turns[end - 1]!.role === 'assistant') end--;
  // A chat with no message of the user (a scheduled run's) keeps what it has: nothing marks
  // where the running turn began.
  return end === 0 ? turns : turns.slice(0, end);
}
