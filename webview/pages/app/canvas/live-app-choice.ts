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

/** What the running card says of its app: that a later version waits, or that it is being tested. */
export function notice(choice: Choice, running: Card | undefined, testing: boolean): 'newer' | 'testing' | null {
  if (!running) return null;
  const { latest } = choice;
  if (latest?.id === running.id && latest.version > running.version) return 'newer';
  return testing ? 'testing' : null;
}

/**
 * The choice after seeing `cards`, the ones drawn now. A card further down the conversation, or a
 * later version of the same app, takes over. Older cards coming back into view, or the newest
 * leaving it, change nothing. When the newest is among `undone`, the keys of the versions taken
 * back, the newest card that is left runs in its place. A card the person is `playing` goes on when
 * a later version of its app arrives, whose card then offers to run.
 */
export function choose(before: Choice, cards: readonly Card[], undone: readonly string[] = [], playing: Card | null = null): Choice {
  let top: Card | null = null;
  for (const card of cards) if (!top || card.order >= top.order) top = card;
  if (!top) return before;
  const { latest, chosen } = before;
  if (latest && cardKey(top) === cardKey(latest)) return { latest: top, chosen };
  if (latest && undone.includes(cardKey(latest))) return { latest: top, chosen: chosen === cardKey(latest) ? cardKey(top) : chosen };
  const newer = !latest || top.order > latest.order || (top.id === latest.id && top.version > latest.version);
  if (!newer) return before;
  const goesOn = playing !== null && chosen === cardKey(playing) && top.id === playing.id;
  return { latest: top, chosen: goesOn ? chosen : cardKey(top) };
}

/** Which of `cards` show an app that has a later version in the chat, as `latest` or drawn now: these take one row until one runs. */
export function earlierVersions(cards: readonly Card[], latest: Card | null): Set<number> {
  const newest = new Map<string, number>();
  for (const { id, version } of latest ? [...cards, latest] : cards) newest.set(id, Math.max(version, newest.get(id) ?? 0));
  // Version 0 is a card that does not say which version it shows: the current one.
  return new Set(cards.flatMap((card, i) => (card.version > 0 && card.version < newest.get(card.id)! ? [i] : [])));
}
