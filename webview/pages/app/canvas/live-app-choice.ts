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
 * leaving it, change nothing.
 */
export function choose(before: Choice, cards: readonly Card[]): Choice {
  let top: Card | null = null;
  for (const card of cards) if (!top || card.order >= top.order) top = card;
  if (!top) return before;
  const { latest, chosen } = before;
  if (latest && cardKey(top) === cardKey(latest)) return { latest: top, chosen };
  const newer = !latest || top.order > latest.order || (top.id === latest.id && top.version > latest.version);
  return newer ? { latest: top, chosen: cardKey(top) } : before;
}

/** Which of `cards` show an app that has a later version in the chat, as `latest` or drawn now: these take one row until one runs. */
export function earlierVersions(cards: readonly Card[], latest: Card | null): Set<number> {
  const newest = new Map<string, number>();
  for (const { id, version } of latest ? [...cards, latest] : cards) newest.set(id, Math.max(version, newest.get(id) ?? 0));
  // Version 0 is a card that does not say which version it shows: the current one.
  return new Set(cards.flatMap((card, i) => (card.version > 0 && card.version < newest.get(card.id)! ? [i] : [])));
}
