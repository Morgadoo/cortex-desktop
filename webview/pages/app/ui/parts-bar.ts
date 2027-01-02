/**
 * A bar split into named parts, with a row under it for each: its words, its value and its share of
 * the whole. The bar is only a picture of the rows, so nothing depends on its colours and a screen
 * reader skips it. A part with parts of its own opens to them.
 */
import { wholeShare } from '../core/locale';
import { h } from './h';

export interface BarPart {
  label: string;
  /** What it amounts to, as shown: "2,450 tokens", "1 h 10 min". */
  value: string;
  size: number;
  /** Its colour, 1 to 6 (`--part-1`…): the same for the same thing, whatever the order. */
  tone?: number;
  /** A stored name beside the words, for advanced options. */
  name?: string | null;
  parts?: BarPart[];
}

export function partsBar(parts: BarPart[]): HTMLElement {
  const total = parts.reduce((n, p) => n + p.size, 0) || 1;
  const colour = (p: BarPart) => `var(--part-${p.tone ?? 6})`;
  const cells = (p: BarPart) => [
    h('span', { class: 'parts-mark', style: p.tone ? { background: colour(p) } : {} }),
    h('span', { class: 'parts-label' }, h('span', {}, p.label), p.name ? h('code', { class: 'no-translate', dir: 'ltr' }, p.name) : null),
    h('span', { class: 'parts-value' }, p.value),
    h('span', { class: 'parts-share no-translate', dir: 'ltr' }, wholeShare(p.size / total)),
  ];
  return h(
    'div',
    { class: 'parts' },
    h('div', { class: 'parts-bar', 'aria-hidden': 'true' }, ...parts.map((p) => h('span', { style: { 'flex-grow': String(p.size), background: colour(p) } }))),
    parts.map((p) => (p.parts?.length ? h('details', {}, h('summary', { class: 'parts-row' }, cells(p)), ...p.parts.map((inner) => h('div', { class: 'parts-row inner' }, cells(inner)))) : h('div', { class: 'parts-row' }, cells(p))))
  );
}
