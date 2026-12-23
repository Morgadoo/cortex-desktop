/**
 * A connection as one row, like the apps' (change `settings-in-order`, D5): what it is for and
 * "Set up", or what it is connected to and "Settings". Its form opens inside it, only when asked,
 * and the row keeps its place whatever its state.
 */
import { clear, h } from '../../ui/h';
import { icon } from '../../ui/icons';

/** The rows the person has open, kept when the page draws them again. */
const open = new Set<string>();

export interface ConnectionRow {
  el: HTMLElement;
  /** `connected` says what it is connected to, in one or more phrases, or null while it is not set up; `paused`, that it is set up and off. */
  show(state: { connected: string[] | null; paused?: string }): void;
}

export function connectionRow(id: string, about: { icon: string; name: string; purpose: string }, body: HTMLElement): ConnectionRow {
  const line = h('small', { class: 'muted' });
  const paused = h('span', { class: 'status-badge', hidden: true });
  const action = h('button', { class: 'btn btn-secondary btn-sm' });
  const el = h(
    'details',
    { class: 'connector', open: open.has(id), dataset: { connection: id } },
    h('summary', {}, h('span', { class: 'connector-icon glyph' }, icon(about.icon, 28)), h('span', { class: 'connector-text' }, h('strong', {}, about.name), line), paused, action),
    h('div', { class: 'connection-form' }, body)
  );
  el.addEventListener('toggle', () => (el.open ? open.add(id) : open.delete(id)));
  action.addEventListener('click', (e) => {
    e.preventDefault();
    e.stopPropagation();
    el.open = true;
    el.querySelector<HTMLElement>('.connection-form :is(input, select, button)')?.focus();
  });
  const show: ConnectionRow['show'] = (state) => {
    // Each phrase its own text, so each is translated whole.
    clear(
      line,
      (state.connected ?? [about.purpose]).flatMap((phrase, i) => [i ? ' · ' : null, h('span', {}, phrase)])
    );
    action.textContent = state.connected === null ? 'Set up' : 'Settings';
    paused.hidden = !state.paused;
    paused.textContent = state.paused ?? '';
  };
  show({ connected: null });
  return { el, show };
}
