/** What the person does with the messages they write while a turn runs (`queue.ts`). */
import { api } from '../core/api';
import { changed } from '../core/state';
import { addSteer, dropSteer, holdQueue, queued, setQueue } from './queue';
import { send } from './send';
import { wasTyped } from './drafts';

/**
 * Gives `text` to the running task of `id`, which it joins at its next step. False when the task
 * had already ended: the caller has the text back.
 */
export async function steer(id: string, text: string, own: boolean): Promise<boolean> {
  const sent = addSteer(id, text);
  changed({ live: id });
  const taken = await api.steer(id, text, own).catch(() => false);
  // Refused, but the turn's end already put it in the queue: it is there to send.
  if (taken || !dropSteer(id, sent)) return true;
  changed({ live: id });
  return false;
}

/** Sends a message taken from the queue; one that does not go is first in it again, and waits. */
export async function sendQueued(id: string, text: string): Promise<boolean> {
  if (await send(text, id, [], undefined, undefined, [], wasTyped(text))) return true;
  setQueue(id, [text, ...(queued.get(id) ?? [])]);
  holdQueue(id);
  return false;
}
