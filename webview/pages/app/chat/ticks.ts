/** A list with boxes in a saved answer: the person ticks it there, and the chat keeps it. */
import type { Part } from '../core/api';
import { call } from '../core/call';
import { boxes, ticked } from './tick-text';

// One at a time: each starts from the text that the one before it saved.
let saving: Promise<void> = Promise.resolve();

/** Lets the boxes that `el` drew of `part` be ticked. `index` is the turn's, as ratings use. */
export function keepTicks(el: HTMLElement, part: Extract<Part, { kind: 'text' }>, conversationId: string, index: number) {
  const drawn = [...el.querySelectorAll<HTMLInputElement>('.task-box')];
  // When what is drawn is not what is found in the text, a tick could go to another line.
  if (!drawn.length || !Number.isInteger(index) || drawn.length !== boxes(part.text).length) return;
  drawn.forEach((box, nth) => {
    box.disabled = false;
    box.addEventListener('change', () => {
      const on = box.checked;
      saving = saving.then(async () => {
        const after = ticked(part.text, nth, on);
        if (after === part.text) return;
        try {
          await call('chat_tick', { id: conversationId, index, before: part.text, after });
          part.text = after;
        } catch {
          // Already shown.
          box.checked = !on;
        }
      });
    });
  });
}
