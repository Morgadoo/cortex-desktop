/**
 * Reading ahead (R5.20): when the person starts to write, the engine is told what the message will
 * go with, and a model on this computer reads the instructions and the chat meanwhile. The words
 * themselves are not sent, and the engine decides whether there is anything to read.
 */
import { api, newId } from '../core/api';

type Turn = { conversationId: string | null; model: string | null };

/** What the engine was last told, until that message is sent or given up. */
let told = '';

/** The person changed the text; `turn` is what it would be sent with, `null` when nobody can tell yet. */
export function writing<T extends Turn>(text: string, turn: T | null): void {
  if (!text.trim()) {
    sent();
    return;
  }
  // Only a model on this computer reads ahead; the engine knows which one a profile stands for.
  if (!turn?.model || !/^(local|profile)\//.test(turn.model)) return;
  const now = JSON.stringify(turn);
  if (now === told) return;
  told = now;
  // A failure costs only the time that would have been saved.
  api.readAhead({ ...turn, conversationId: turn.conversationId ?? newId(), model: turn.model }).catch(() => {});
}

/** The box is empty again: the next message starts anew. */
export function sent(): void {
  told = '';
}
