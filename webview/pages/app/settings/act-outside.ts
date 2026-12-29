/**
 * "Send messages and act on websites" (change `automatic-scope-unattended`): the switch of each
 * routine and each messenger, off until the person turns it on, and apart from "Allow changes".
 */
import { api } from '../core/api';
import { h } from '../ui/h';
import { row } from './row';

const HELP = {
  routine: 'Let runs do this without asking. To publish or pay, or after reading pages or messages, a run still asks.',
  messenger: 'Let chats you start there do this without asking. To publish or pay, or after reading pages or messages, they still need your approval.',
};

export interface ActOutsideRow {
  el: HTMLElement;
  /** What to save: `undefined` while the person has not answered. */
  read(): boolean | undefined;
}

/**
 * The row, for a routine's editor or a messenger's card. While the person has every message asked
 * about, it shows off and cannot be changed, and what was saved stays as it is.
 */
export function actOutsideRow(saved: boolean | undefined, place: keyof typeof HELP, onChange?: (on: boolean) => void): ActOutsideRow {
  const input = h('input', { type: 'checkbox', role: 'switch', class: 'switch', checked: saved ?? false, 'aria-label': 'Send messages and act on websites' });
  input.addEventListener('change', () => onChange?.(input.checked));
  const el = row('Send messages and act on websites', HELP[place], input);
  void api.appSettings().then(
    (settings) => {
      if (!settings.always_ask_to_send) return;
      input.checked = false;
      input.disabled = true;
      el.querySelector('small')!.textContent = 'Off, because you chose “Always ask before sending messages and paying” in Settings, under Privacy & permissions.';
    },
    // Already shown; the app still asks where that setting is on.
    () => undefined
  );
  return { el, read: () => (input.disabled ? saved : input.checked) };
}
