/** The key-figures widget: one to six numbers, each with its unit and, when given, its change in percent. */
import { h } from '../../ui/h';
import { icon } from '../../ui/icons';
import { deltaText, formatNumber, type Stat } from './spec';

/** Whether a change is shown as up, down or flat; the colour says no more than the arrow. */
export function trend(delta: number | undefined): 'up' | 'down' | 'flat' | null {
  if (delta === undefined) return null;
  return delta > 0 ? 'up' : delta < 0 ? 'down' : 'flat';
}

export function renderStat(w: Stat): Node[] {
  return [
    h(
      'div',
      { class: `w-figures n${Math.min(w.items.length, 3)}` },
      w.items.map((f) => {
        const way = trend(f.delta);
        return h(
          'div',
          { class: 'w-figure' },
          h('div', { class: 'w-figure-label no-translate' }, f.label),
          h('div', { class: 'w-figure-value' }, h('span', {}, formatNumber(f.value)), f.unit ? h('span', { class: 'w-unit no-translate' }, f.unit) : null),
          way && f.delta !== undefined ? h('div', { class: `w-delta ${way}` }, way === 'flat' ? null : icon(way === 'up' ? 'trend' : 'arrowDown', 12), h('span', {}, deltaText(f.delta))) : null
        );
      })
    ),
  ];
}
