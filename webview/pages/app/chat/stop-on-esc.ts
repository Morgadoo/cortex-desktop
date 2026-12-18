/**
 * Esc stops the reply streaming in the open chat, the same as the stop button (UX audit U2-12),
 * unless something else answers it first (`esc-order.ts` says in which order). It listens on the
 * window in the bubble phase, so every handler below has had the key: the menus (capture), the
 * dialogs and the palette (document), the fields (their own element). A second Esc while the stop
 * is on its way does nothing more. Started once per window.
 */
import { api } from '../core/api';
import { composer } from './composer/current';
import { type EscFocus, type EscOwner, escOwner, escStopsReply } from './esc-order';

/** A focused element with keys of its own: a field other than the message box, or a card that answers Esc. */
function focusOf(target: EventTarget | null): EscFocus {
  const el = target instanceof HTMLElement ? target : null;
  if (!el) return 'other';
  if (el.closest('.side-panel')) return 'panel';
  if (el === composer?.textarea) return 'other';
  if (el.matches('input:not([type="checkbox"]):not([type="radio"]):not([type="button"]), textarea, select, [contenteditable=""], [contenteditable="true"]') || el.closest('.question-card')) return 'field';
  return 'other';
}

/** Whether the open chat's reply is streaming: its message box is on screen and running. */
function streaming(): boolean {
  return Boolean(composer?.el.isConnected && composer.running());
}

/** Who answers this Esc, read from the page as it is now. */
export function escOwnerOf(e: KeyboardEvent): EscOwner {
  return escOwner({
    handled: e.defaultPrevented,
    menuOpen: Boolean(document.querySelector('.popover:not(.leaving)')),
    dialogOpen: Boolean(document.querySelector('.modal-backdrop:not(.leaving)')),
    focus: focusOf(e.target),
    panelOpen: Boolean(document.querySelector('.with-panel')),
    streaming: streaming() && composer.conversationId !== stopping,
    stopsReply: escStopsReply.get(),
  });
}

/**
 * The chat view's side panel closes on Esc when the order gives Esc to it: a streaming reply is
 * stopped first, unless the focus is in the panel.
 */
export function closePanelOnEsc(view: HTMLElement, close: () => void): void {
  view.addEventListener('keydown', (e) => {
    if (e.key !== 'Escape' || !view.classList.contains('with-panel') || escOwnerOf(e) !== 'panel') return;
    e.preventDefault();
    close();
  });
}

/** The chat whose stop was asked and has not ended yet. */
let stopping: string | null = null;
let started = false;

export function watchEscToStop(): void {
  if (started) return;
  started = true;
  window.addEventListener('keydown', (e) => {
    if (e.key !== 'Escape' || e.repeat || e.isComposing) return;
    if (escOwnerOf(e) !== 'stream' || !composer.conversationId) return;
    e.preventDefault();
    const id = composer.conversationId;
    stopping = id;
    void api
      .cancel(id)
      .catch(() => undefined)
      .finally(() => {
        if (stopping === id) stopping = null;
      });
  });
}
