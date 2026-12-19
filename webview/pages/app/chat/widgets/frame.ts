/**
 * The frame every answer widget shares: a heading with the kind's icon and title, the body, an
 * optional row of actions, and the widget as text for a screen reader. One region per widget,
 * named by its title; all text goes in as text (`h`), never as markup.
 */
import { h } from '../../ui/h';
import { icon } from '../../ui/icons';
import type { IconName } from '../../ui/icon-glyphs';

export interface FrameParts {
  kind: string;
  icon: string;
  /** The heading: the model's (not translated) or the app's default (translated). */
  title: string;
  titleIsModel: boolean;
  /** The widget as text (spec.ts `altText`), read by screen readers. */
  alt: string;
  body: Node[];
  /** A note at the right of the heading. */
  stamp?: Node | string;
  foot?: Node[];
  /** Distinct per widget, for the description's id. */
  key: string;
}

/** The widget's region. */
export function frame(p: FrameParts): HTMLElement {
  const altId = `widget-alt-${p.key.replace(/[^A-Za-z0-9_-]/g, '')}`;
  return h(
    'section',
    { class: `answer-widget w-${p.kind}`, role: 'group', 'aria-label': p.title, 'aria-describedby': altId, dataset: { kind: p.kind } },
    h(
      'div',
      { class: 'w-head' },
      h('span', { class: 'w-badge', 'aria-hidden': 'true' }, icon(p.icon as IconName, 14)),
      h('span', { class: p.titleIsModel ? 'w-title no-translate' : 'w-title' }, p.title),
      h('span', { class: 'w-space' }),
      p.stamp ? h('span', { class: 'w-stamp' }, p.stamp) : null
    ),
    h('div', { class: 'w-body' }, p.body),
    p.foot?.length ? h('div', { class: 'w-foot' }, p.foot) : null,
    h('p', { class: 'sr-only', id: altId }, p.alt)
  );
}

/**
 * A widget the app cannot draw: the parameters were wrong, or a newer build saved a kind this
 * one does not know. One sentence for the person; the reason under Details.
 */
export function errorFrame(kind: string, reason: string, key: string, reasonIsApp = true): HTMLElement {
  const said = 'The assistant asked for a widget this version of Cortex could not draw.';
  return frame({
    kind: 'error',
    icon: 'info',
    title: 'Widget not shown',
    titleIsModel: false,
    alt: said,
    key,
    body: [
      h('p', { class: 'w-error-text' }, said),
      h('details', { class: 'w-error-details' }, h('summary', {}, 'Details'), h('div', {}, kind ? h('code', {}, kind) : null, ' ', h('span', { class: reasonIsApp ? '' : 'no-translate' }, reason))),
    ],
  });
}

/** A small button of a widget's action row. */
export function action(label: string, iconName: string, onClick: () => void, primary = false): HTMLButtonElement {
  return h('button', { class: primary ? 'w-btn primary' : 'w-btn', type: 'button', on: { click: onClick } }, icon(iconName as IconName, 14), h('span', {}, label));
}
