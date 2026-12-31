/**
 * A small, calm "Private" mark in the composer while Privado is on (UX audit U1-04): before it,
 * nothing showed the state until a message was refused. Clicking it says what Privado does in
 * one sentence and links to the setting. The state is read from the backend when a chat opens
 * and whenever Privado is switched here (`PRIVATE_CHANGED`), with the models here, so the
 * composer can name the one that answers (`private-answer.ts`, audit C9).
 */
import { api } from '../../core/api';
import type { ProfilesView } from '../../core/generated/ipc';
import { callQuiet, invoke } from '../../core/call';
import { h } from '../../ui/h';
import { icon } from '../../ui/icons';
import { popover } from '../../ui/overlay';

/** Sent on `window` after Privado is switched on or off in the window. */
export const PRIVATE_CHANGED = 'cortex:private-changed';

/** Privado's state as last read: null before the first read. */
let known: boolean | null = null;
/** Whether "In Private, allow internet search" is on, as last read. */
let webSearch = false;
/** The profiles' view as last read: who answers here. */
let lastView: ProfilesView | null = null;
const watchers = new Set<() => void>();

/** The read under way: a server on this computer may take seconds to say which models it has. */
let reading: Promise<ProfilesView | null> | null = null;

/** Who answers here, asked again. Everyone who asks while a read is under way shares it. */
export function readProfiles(): Promise<ProfilesView | null> {
  return reading ?? keep(read());
}

/** After a change here, what a read under way brings may be from before it: another one follows. */
function readAgain(): Promise<ProfilesView | null> {
  return keep((reading ?? Promise.resolve(null)).then(read));
}

function keep(read: Promise<ProfilesView | null>): Promise<ProfilesView | null> {
  reading = read;
  const over = () => {
    if (reading === read) reading = null;
  };
  void read.then(over, over);
  return read;
}

/** Reads Privado's state and who answers here; tells the watchers when one changed. */
async function read(): Promise<ProfilesView | null> {
  const view = (await callQuiet<ProfilesView>('chat_model_profiles')) ?? null;
  const now = view ? { on: view.settings.private, web: view.settings.privateWebSearch } : { on: known, web: webSearch };
  // A model downloaded or removed here changes who answers, as Privado switched does.
  const here = (v: ProfilesView | null) => JSON.stringify(v?.local ?? null);
  const moved = view !== null && here(view) !== here(lastView);
  if (view) lastView = view;
  if (now.on === known && now.web === webSearch && !moved) return view;
  known = now.on;
  webSearch = now.web;
  for (const w of watchers) w();
  return view;
}

/** The profiles' view as last read, or null before the first read. */
export function privateView(): ProfilesView | null {
  return lastView;
}

/** Calls `redraw` whenever Privado turns on or off. */
export function watchPrivate(redraw: () => void): void {
  watchers.add(redraw);
}

if (typeof window !== 'undefined') window.addEventListener(PRIVATE_CHANGED, () => void readAgain());

/** Why Privado is on when the person did not turn it on (`providers::load`). */
export const UNREADABLE =
  'Cortex could not read your model settings, so Private is on and nothing is sent. If files wait under “Encrypt data on this computer” in Settings, decide there first. Otherwise, turning Private off saves new settings: set up your services again.';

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
  // With web search allowed, the mark says so: the one thing that may leave.
  const badge = webSearch
    ? h('button', { class: 'private-badge', type: 'button', title: 'Private is on, with web search allowed' }, icon('shield', 14), h('span', {}, 'Private + web search'))
    : h('button', { class: 'private-badge', type: 'button', title: 'Private is on' }, icon('shield', 14), h('span', {}, 'Private'));
  badge.addEventListener('click', () => {
    const close = popover(
      badge,
      h(
        'div',
        { class: 'menu private-explain' },
        h('p', { class: 'menu-note' }, 'Private is on: your messages and files stay on this computer, and a model here answers them.'),
        lastView?.unreadable ? h('p', { class: 'menu-note' }, UNREADABLE) : null,
        webSearch ? h('p', { class: 'menu-note' }, 'Web search is allowed: your search words go to the search engine you chose. Nothing else leaves.') : null,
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
