/**
 * The reading column's width (owner's request, 2026-12-17): the normal column, about 820 px, or
 * the whole width of the window, and back. A button in the chat header and Mod+Shift+E switch it;
 * the choice is kept on this device. It is not the composer's ⤢, which only makes the message box
 * taller. The page reads `html[data-column]` (composer.css).
 */
import { textPref } from '../core/prefs';
import { h } from '../ui/h';
import { icon } from '../ui/icons';

export type ColumnWidth = 'normal' | 'full';

const stored = textPref('cortex.columnWidth');

/** The stored width; anything unknown is the normal column. */
export function readWidth(value: string | null): ColumnWidth {
  return value === 'full' ? 'full' : 'normal';
}

export function columnWidth(): ColumnWidth {
  return readWidth(stored.get());
}

/** Puts the stored width on the page. */
export function applyColumnWidth(): void {
  document.documentElement.dataset.column = columnWidth();
}

/** Switches to the other width, keeps it and applies it; returns the new one. */
export function toggleColumnWidth(): ColumnWidth {
  const next: ColumnWidth = columnWidth() === 'full' ? 'normal' : 'full';
  stored.set(next);
  applyColumnWidth();
  for (const b of document.querySelectorAll<HTMLElement>('.column-width-btn')) drawButton(b);
  return next;
}

function drawButton(button: HTMLElement) {
  const full = columnWidth() === 'full';
  const label = full ? 'Normal width' : 'Full width';
  button.title = label;
  button.setAttribute('aria-label', label);
  button.setAttribute('aria-pressed', String(full));
  button.classList.toggle('active', full);
}

/** The header's button. */
export function columnWidthButton(): HTMLElement {
  const button = h('button', { class: 'icon-btn column-width-btn', type: 'button', on: { click: () => toggleColumnWidth() } }, icon('columns', 18));
  drawButton(button);
  return button;
}
