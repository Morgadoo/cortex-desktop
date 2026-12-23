/**
 * "For specialists": the closed group at the end of a section, or of a card, for what needs
 * knowledge of how Cortex works inside (change `settings-plain-words`, D6). The schema marks the
 * settings (`specialist`); the search and links open the group at the setting.
 */
import { h } from '../ui/h';

export function forSpecialists(open: boolean, draw: (into: HTMLElement) => void | Promise<void>, toggled?: (open: boolean) => void): { el: HTMLElement; ready: Promise<void> } {
  const inside = h('div', { class: 'settings-more' });
  const el = h(
    'details',
    { class: 'settings-specialists', open },
    h('summary', { class: 'settings-more-line' }, h('span', {}, h('span', {}, 'For specialists'), h('small', { class: 'muted' }, 'The usual choices suit almost everyone.'))),
    inside
  );
  // Drawn when first opened: some of these ask the engine for lists.
  let drawn: Promise<void> | null = null;
  const show = (): Promise<void> => (drawn ??= Promise.resolve(draw(inside)));
  el.addEventListener('toggle', () => {
    toggled?.(el.open);
    if (el.open) void show();
  });
  return { el, ready: open ? show() : Promise.resolve() };
}
