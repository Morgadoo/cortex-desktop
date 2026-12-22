/** What one run made, as sibling buttons: each file by its kind and name, and the rest on request. */
import type { ArtifactType } from '../core/generated/ipc';
import { kindDef } from '../canvas/gallery-model';
import { plural } from '../core/plural';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { COMPACT_ROUTINE_OUTPUT_LIMIT, type RoutineOutputView } from './recorded-results-model';

export interface StripItem {
  /** Names the button across redraws; never a title or a path. */
  key: string;
  title: string;
  /** Tells equal titles apart, counted from one. */
  ordinal: number | null;
  type: ArtifactType;
  report: boolean;
  open: () => void;
}

/** A recorded output's key: the exact version, so another version is another button. */
export function outputKey(view: RoutineOutputView): string {
  return `${view.output.artifactId}:${view.output.versionId}`;
}

export function recordedItem(view: RoutineOutputView, open: () => void): StripItem {
  const { title, artifactType, report } = view.output;
  return { key: outputKey(view), title, ordinal: view.ordinal, type: artifactType, report, open };
}

/** `more` shows the first four until it is expanded; without it, everything shows. */
export function resultStrip(items: readonly StripItem[], more?: { key: string; expanded: boolean; toggle: () => void }): HTMLElement {
  const shown = more && !more.expanded ? items.slice(0, COMPACT_ROUTINE_OUTPUT_LIMIT) : items;
  const hidden = items.length - COMPACT_ROUTINE_OUTPUT_LIMIT;
  return h(
    'div',
    { class: 'run-outputs' },
    shown.map((item) =>
      h(
        'button',
        { class: 'result-chip', title: item.report ? 'The run’s report' : kindDef(item.type).label, 'data-result-key': item.key, on: { click: item.open } },
        icon(kindDef(item.type).icon, 13),
        // The report repeats its routine's name, so it is called what it is.
        item.report ? h('span', {}, 'Report') : h('span', { class: 'no-translate' }, item.title),
        // Beside the name, not in it: a long name is cut short and its number must stay.
        item.report || item.ordinal === null ? null : h('span', { class: 'run-ordinal' }, `(${item.ordinal})`)
      )
    ),
    more && hidden > 0
      ? h('button', { class: 'result-chip more', 'aria-expanded': String(more.expanded), 'data-result-key': more.key, on: { click: more.toggle } }, more.expanded ? 'Less' : plural(hidden, { one: '{0} more', other: '{0} more' }))
      : null
  );
}
