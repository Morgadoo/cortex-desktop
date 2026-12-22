/**
 * What the person wrote while a turn runs and the conversation does not have yet: guidance on its
 * way to the running task, and messages for after it. Kept on this device until it is delivered,
 * sent or removed, except a temporary chat's. Also the follow-ups suggested when a turn ends.
 */
import type { LimitStop } from '../core/generated/ipc';
import { json } from '../core/prefs';
import { temporaryChats } from './drafts';

/** Messages queued behind a running task, by conversation. */
export const queued = new Map<string, string[]>();
/** Conversations whose queue waits instead of sending when a turn ends. */
export const pausedQueues = new Set<string>();

interface Steer {
  text: string;
  /** When it was sent (epoch ms), to find it in the saved conversation. */
  at: number;
  /** Sent before this window opened: only the saved conversation says whether it was delivered. */
  earlier?: boolean;
}
/** Guidance sent to a running task that has not joined it yet, by conversation. */
const steering = new Map<string, Steer[]>();

interface Saved {
  queues?: Record<string, string[]>;
  paused?: string[];
  steers?: Record<string, Steer[]>;
}
const queuesPref = json<Saved>('cortex.queue', () => ({}));

/** Reads what this device kept, as a window opens. */
export function loadQueues() {
  for (const kept of [queued, pausedQueues, steering]) kept.clear();
  try {
    const saved = queuesPref.get();
    for (const [id, list] of Object.entries(saved.queues ?? {})) if (Array.isArray(list) && list.length) queued.set(id, list.map(String));
    for (const id of saved.paused ?? []) pausedQueues.add(id);
    for (const [id, list] of Object.entries(saved.steers ?? {}))
      if (Array.isArray(list) && list.length)
        steering.set(
          id,
          list.map(({ text, at }) => ({ text: String(text), at: Number(at), earlier: true }))
        );
  } catch {
    // Unreadable: start empty.
  }
}
loadQueues();

/** Saves what chat `id` has waiting. Only its own entries: another window keeps other chats'. */
export function saveQueue(id: string) {
  if (temporaryChats.has(id)) return;
  const { queues = {}, paused = [], steers = {} } = queuesPref.get();
  const list = queued.get(id);
  const sent = steering.get(id);
  if (list) queues[id] = list;
  else delete queues[id];
  if (sent) steers[id] = sent.map(({ text, at }) => ({ text, at }));
  else delete steers[id];
  // Kept for this session only when storage is unavailable.
  queuesPref.set({ queues, steers, paused: [...paused.filter((p) => p !== id), ...(list && pausedQueues.has(id) ? [id] : [])] });
}

export function setQueue(id: string, list: string[]) {
  if (list.length) queued.set(id, list);
  else {
    queued.delete(id);
    pausedQueues.delete(id);
  }
  saveQueue(id);
}

/** Keeps what `id` has queued until the person sends it. */
export function holdQueue(id: string) {
  if (!queued.has(id) || pausedQueues.has(id)) return;
  pausedQueues.add(id);
  saveQueue(id);
}

function setSteers(id: string, list: Steer[]) {
  if (list.length) steering.set(id, list);
  else steering.delete(id);
  saveQueue(id);
}

/** The guidance on its way to the running task of `id`, in the order it was sent. */
export function steersWaiting(id: string): string[] {
  return (steering.get(id) ?? []).map((s) => s.text);
}

export function addSteer(id: string, text: string): Steer {
  const steer = { text, at: Date.now() };
  setSteers(id, [...(steering.get(id) ?? []), steer]);
  return steer;
}

/** Takes back guidance the task did not accept; false when it is no longer on its way. */
export function dropSteer(id: string, steer: Steer): boolean {
  const list = steering.get(id) ?? [];
  if (!list.includes(steer)) return false;
  setSteers(
    id,
    list.filter((s) => s !== steer)
  );
  return true;
}

/** The task has it: it is in the conversation now. */
export function steerDelivered(id: string, text: string) {
  const sent = (steering.get(id) ?? []).find((s) => s.text === text);
  if (sent) dropSteer(id, sent);
}

/**
 * The turn of `id` ended: guidance that never joined it goes first in the queue. After a failure
 * or a stop (not `clean`) everything waits for the person. True when guidance from before this
 * window opened is left, which [`settleEarlier`] sorts out with the saved conversation.
 */
export function settleQueue(id: string, clean: boolean): boolean {
  const list = steering.get(id) ?? [];
  const undelivered = list.filter((s) => !s.earlier).map((s) => s.text);
  if (undelivered.length) {
    steering.set(
      id,
      list.filter((s) => s.earlier)
    );
    if (!steering.get(id)!.length) steering.delete(id);
    setQueue(id, [...undelivered, ...(queued.get(id) ?? [])]);
  }
  if (!clean) holdQueue(id);
  return steering.has(id);
}

/** How a message that joined a running task starts in the conversation (`turn_parts.rs`). */
// i18n-ok: part of the message the model reads, in English whatever the interface language.
export const STEERED = '(Sent while you were working) ';

interface SavedChat {
  id: string;
  running: boolean;
  turns: { role: string; time?: string | null; parts: { kind: string; text?: string }[] }[];
}

/** Chats with something waiting from before this window opened. */
export function earlierChats(): string[] {
  return [...new Set([...queued.keys(), ...steering.keys()])];
}

/**
 * Sorts out what `chat` had waiting before this window opened. Guidance its turns have was
 * delivered; with no turn running (Cortex closed in the middle), the rest waits for the person.
 */
export function settleEarlier(chat: SavedChat) {
  const { id } = chat;
  const joined = chat.turns.filter((t) => t.role === 'user' && t.time).map((t) => ({ at: Date.parse(t.time!), text: t.parts.find((p) => p.kind === 'text')?.text }));
  const list = steering.get(id) ?? [];
  const left: Steer[] = [];
  // Each turn answers for one piece of guidance: the same words sent again need a later turn.
  const answered = new Map<string, number>();
  for (const steer of list) {
    const at = Math.max(steer.at, answered.get(steer.text) ?? 0);
    const turn = steer.earlier ? joined.find((t) => t.at >= at && t.text === STEERED + steer.text) : undefined;
    if (turn) answered.set(steer.text, turn.at + 1);
    else left.push({ ...steer, at });
  }
  if (chat.running) {
    if (left.length < list.length) setSteers(id, left);
    return;
  }
  steering.delete(id);
  setQueue(id, [...left.map((s) => s.text), ...(queued.get(id) ?? [])]);
  holdQueue(id);
}

interface QueueActions {
  renderChips(): void;
  send(text: string, id: string): void;
  suggest(id: string): void;
}

/** A limit also emits done. Wait for the person if the saved outcome is unknown. */
export function finishQueue(id: string, ok: boolean, saved: { limitStop?: LimitStop } | undefined, actions: QueueActions) {
  const list = queued.get(id);
  const automatic = ok && saved && !saved.limitStop;
  if (!list?.length) {
    if (automatic) actions.suggest(id);
    return;
  }
  if (!automatic) holdQueue(id);
  const next = automatic && !pausedQueues.has(id) ? list[0] : undefined;
  if (next !== undefined) setQueue(id, list.slice(1));
  actions.renderChips();
  if (next !== undefined) actions.send(next, id);
}

/** Suggested next messages under the last answer, by conversation. */
export const followUps = new Map<string, string[]>();
