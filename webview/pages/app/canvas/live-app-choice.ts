/** Which of a chat's app cards runs (`live-app.ts`): the newest, until the person picks another. */

export interface Card {
  /** The artifact and the version the card shows. */
  id: string;
  version: number;
  /** Its place in the conversation: the later card has the larger number. */
  order: number;
}

export interface Choice {
  latest: Card | null;
  /** The key of the card that may run; null while none may. */
  chosen: string | null;
}

export const cardKey = (card: Pick<Card, 'id' | 'version'>): string => `${card.id}@${card.version}`;

/**
 * The choice after seeing `cards`, the ones drawn now. A card further down the conversation, or a
 * later version of the same app, takes over. Older cards coming back into view, or the newest
 * leaving it, change nothing. When the newest is among `undone`, the keys of the versions taken
 * back, the newest card that is left runs in its place.
 */
export function choose(before: Choice, cards: readonly Card[], undone: readonly string[] = []): Choice {
  let top: Card | null = null;
  for (const card of cards) if (!top || card.order >= top.order) top = card;
  if (!top) return before;
  const { latest, chosen } = before;
  if (latest && cardKey(top) === cardKey(latest)) return { latest: top, chosen };
  if (latest && undone.includes(cardKey(latest))) return { latest: top, chosen: chosen === cardKey(latest) ? cardKey(top) : chosen };
  const newer = !latest || top.order > latest.order || (top.id === latest.id && top.version > latest.version);
  return newer ? { latest: top, chosen: cardKey(top) } : before;
}
