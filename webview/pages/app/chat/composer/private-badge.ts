/**
 * A small, calm "Private" mark in the composer while Privado is on (UX audit U1-04): before it,
 * nothing showed the state until a message was refused. Clicking it says what Privado does in
 * one sentence and links to the setting. The state is read from the backend when a chat opens
 * and whenever Privado is switched here (`PRIVATE_CHANGED`).
 */
import { api } from '../../core/api';
import { invoke } from '../../core/call';
import { h } from '../../ui/h';
import { icon } from '../../ui/icons';
import { popover } from '../../ui/overlay';

/** Sent on `window` after Privado is switched on or off in the window. */
export const PRIVATE_CHANGED = 'cortex:private-changed';

/** Privado's state as last read: null before the first read. */
let known: boolean | null = null;
const watchers = new Set<() => void>();

/** Reads Privado's state; tells the watchers when it changed. */
export async function refreshPrivate(): Promise<void> {
  const on = await api
    .modelProfiles()
    .then((v) => v.settings.private)
    .catch(() => known);
  if (on === known) return;
  known = on;
  for (const w of watchers) w();
}

/** Calls `redraw` whenever Privado turns on or off. */
export function watchPrivate(redraw: () => void): void {
  watchers.add(redraw);
}

if (typeof window !== 'undefined') window.addEventListener(PRIVATE_CHANGED, () => void refreshPrivate());

/** Privado's state as last read (null before the first read), for the command palette. */
export function privateKnown(): boolean | null {
  return known;
}

/** Privado's state now, read from the backend. */
export async function privateNow(): Promise<boolean> {
  return (await api.modelProfiles()).settings.private;
}

/**
 * Switches Privado on or off, as the model menu's switch does: the first time it is on, the short
 * startup test runs once in the background (R5.3); the window is told.
 */
export async function setPrivate(on: boolean): Promise<void> {
  if (on) void invoke('chat_device_test', { onlyIfNeverRun: true }).catch(() => undefined);
  const view = await api.modelProfiles();
  await api.setModelProfiles({ ...view.settings, private: on });
  window.dispatchEvent(new Event(PRIVATE_CHANGED));
}

/** The mark, or null while Privado is off. */
export function privateBadge(openSetting: () => void): HTMLElement | null {
  if (!known) return null;
  const badge = h('button', { class: 'private-badge', type: 'button', title: 'Private is on' }, icon('shield', 14), h('span', {}, 'Private'));
  badge.addEventListener('click', () => {
    const close = popover(
      badge,
      h(
        'div',
        { class: 'menu private-explain' },
        h('p', { class: 'menu-note' }, 'Private is on: your messages and files stay on this computer, and a model here answers them.'),
        h(
          'button',
          {
            class: 'menu-item',
            on: {
              click: () => {
                close();
                openSetting();
              },
            },
          },
          icon('settings', 16),
          h('span', {}, 'Private and local models')
        )
      ),
      'above',
      { focus: true }
    );
  });
  return badge;
}
