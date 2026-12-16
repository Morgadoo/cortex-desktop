/**
 * What changed since the last frame, so a listener of `changed()` redraws only that. A streaming
 * event marks just the chat it belongs to (`{ live: id }`); anything else, and every caller that
 * names nothing, means "everything", which is today's behaviour and the safe default.
 */

/** One change: everything, or only the live turn of one chat. */
export type Topic = 'all' | { live: string };

/** The changes gathered for one frame. `all` wins over the chats in `live`. */
export interface Topics {
  all: boolean;
  live: Set<string>;
}

export function noTopics(): Topics {
  return { all: false, live: new Set() };
}

/** Adds one change to those gathered so far. */
export function merge(pending: Topics, topic: Topic): Topics {
  if (topic === 'all') {
    pending.all = true;
    pending.live.clear();
  } else if (!pending.all) pending.live.add(topic.live);
  return pending;
}
