/**
 * This month's spend for the sidebar footer (roadmap R2.17, report 04 Q7), summed from the chat
 * summaries the window already holds: the same rule as `chat_usage_month`, without reading every
 * conversation from disk on each sidebar redraw. No DOM here, so it is unit-tested.
 */
import { money } from './locale';

/** What a chat summary needs to count towards the month's spend. */
export interface Spent {
  cost: number;
  updatedAt: string;
}

/** The cost of the chats last updated in `now`'s month (local time), archived ones included. */
export function monthCost(chats: readonly Spent[], now: Date = new Date()): number {
  let total = 0;
  for (const c of chats) {
    const at = new Date(c.updatedAt);
    if (at.getFullYear() === now.getFullYear() && at.getMonth() === now.getMonth() && Number.isFinite(c.cost)) total += c.cost;
  }
  return total;
}

/**
 * The footer's spend line, or `null` when no spend is known: models without a price and local
 * models cost 0, and "$0.00" would read as a fact. Prices are kept in US dollars.
 */
export function spendLine(cost: number): string | null {
  return cost > 0 ? `${money(cost)} this month` : null;
}
