/**
 * Who answers Esc (UX audit U2-12), in one order, without the window: what already took the key
 * (a field's own Esc: the slash menu, a suggestion, Vim keys, an inline editor; the palette
 * clearing its text), then an open menu, then a dialog (the palette is one), then a focused field
 * of another kind, then the side panel when the focus is in it, then the reply streaming in the
 * open chat (the same as the stop button), then the side panel. Esc twice to pause the agents'
 * machines (R6.6, `pages/machine-control.ts`) listens before all of these and is not part of the
 * order: every Esc counts towards it, whoever answers.
 */
import { flag } from '../core/prefs';

/** Who answers an Esc. */
export type EscOwner = 'handled' | 'menu' | 'dialog' | 'field' | 'panel' | 'stream' | 'none';

/**
 * Where the focus is when Esc is pressed: a field with keys of its own (any text field but the
 * message box, a select, an editable area, a card that answers Esc), the side panel, or anywhere
 * else (the message box, the conversation, the page).
 */
export type EscFocus = 'field' | 'panel' | 'other';

export interface EscState {
  /** A handler before this one took the key (`defaultPrevented`). */
  handled: boolean;
  menuOpen: boolean;
  dialogOpen: boolean;
  focus: EscFocus;
  panelOpen: boolean;
  /** The open chat's reply is streaming and not yet being stopped. */
  streaming: boolean;
  /** "Esc stops a reply" (Settings → Shortcuts and keyboard, on by default). */
  stopsReply: boolean;
}

export function escOwner(s: EscState): EscOwner {
  if (s.handled) return 'handled';
  if (s.menuOpen) return 'menu';
  if (s.dialogOpen) return 'dialog';
  if (s.focus === 'field') return 'field';
  if (s.panelOpen && s.focus === 'panel') return 'panel';
  if (s.streaming && s.stopsReply) return 'stream';
  if (s.panelOpen) return 'panel';
  return 'none';
}

/** "Esc stops a reply": on by default; off leaves Esc to the menus, dialogs and fields only. */
export const escStopsReply = flag('cortex.escStopsReply', true);
