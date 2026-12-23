/** The settings dialog's row: a label, what it does, and its control. */
import { h } from '../ui/h';

export function row(label: string, description: string, control: HTMLElement): HTMLElement {
  // A switch or a list alone has no name for a screen reader: the row's label is its name.
  if (/^(INPUT|SELECT|TEXTAREA)$/.test(control.tagName) && !control.hasAttribute('aria-label')) control.setAttribute('aria-label', label);
  return h('div', { class: 'setting-row' }, h('div', {}, h('strong', {}, label), description ? h('small', { class: 'muted' }, description) : null), control);
}
