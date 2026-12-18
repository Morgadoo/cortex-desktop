/**
 * The person's avatar in the sidebar footer, its menu and Settings: the initials of the name in
 * Settings → Profile, or a person icon when there is none. It used to show "Y", the initial of the
 * English word "You", in every language (UX audit U3-13).
 */
import { h } from './h';
import { icon } from './icons';

/** Up to two initials of `name`, upper case; empty when there is no name. */
export function initialsOf(name: string): string {
  return name
    .split(/\s+/)
    .filter(Boolean)
    .slice(0, 2)
    .map((w) => [...w][0]!.toLocaleUpperCase())
    .join('');
}

/** The avatar for the person named `name` (empty: no name yet). */
export function userAvatar(name: string): HTMLElement {
  const letters = initialsOf(name);
  return h('span', { class: 'avatar', 'aria-hidden': 'true' }, letters || icon('user', 16));
}
