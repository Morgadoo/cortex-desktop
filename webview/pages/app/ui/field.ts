import { h } from './h';

const fieldPrefix = 'cortex-field-';
let nextFieldId = 0;

function ensureId(element: HTMLElement): string {
  const existing = element.getAttribute('id');
  if (existing) return existing;
  // The counter also distinguishes siblings constructed before either is mounted.
  let id: string;
  do {
    id = `${fieldPrefix}${++nextFieldId}`;
  } while (document.getElementById?.(id));
  element.setAttribute('id', id);
  return id;
}

/** Bind the visible caption and hint without replacing names supplied by the caller. */
export function fieldLabel(text: string, control: HTMLElement, hint?: HTMLElement | null): HTMLElement {
  if (hint) {
    const hintId = ensureId(hint);
    const descriptions = (control.getAttribute('aria-describedby') ?? '').split(/\s+/).filter(Boolean);
    if (!descriptions.includes(hintId)) control.setAttribute('aria-describedby', [...descriptions, hintId].join(' '));
  }

  const tag = control.tagName.toLowerCase();
  const native = tag === 'input' ? control.getAttribute('type')?.toLowerCase() !== 'hidden' : ['button', 'meter', 'output', 'progress', 'select', 'textarea'].includes(tag);
  if (native) return h('label', { for: ensureId(control) }, text);

  // A composite owns its child controls and their individual names.
  const caption = h('span', {}, text);
  if (!control.getAttribute('role')) control.setAttribute('role', 'group');
  if (!control.getAttribute('aria-label') && !control.getAttribute('aria-labelledby')) {
    control.setAttribute('aria-labelledby', ensureId(caption));
  }
  return caption;
}
