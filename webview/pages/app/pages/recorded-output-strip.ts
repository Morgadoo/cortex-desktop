/** Native sibling controls for one recorded invocation's outputs. No content is read here. */
import type { RoutineOutput } from '../core/generated/ipc';
import { kindDef } from '../canvas/gallery-model';
import { h } from '../ui/h';
import { icon } from '../ui/icons';
import { plural } from '../core/plural';
import { COMPACT_ROUTINE_OUTPUT_LIMIT, type RoutineOutputView } from './recorded-results-model';

/** Stable focus/identity key; it never contains a title or a file path. */
export function routineOutputKey(output: RoutineOutput): string {
  return `${output.artifactId}:${output.versionId}`;
}

/** One native button. The visible and accessible label both distinguish equal titles. */
export function recordedOutputButton(view: RoutineOutputView, onOpen: (view: RoutineOutputView) => void): HTMLButtonElement {
  const output = view.output;
  const kind = output.report ? 'The run’s report' : kindDef(output.artifactType).label;
  const button = h(
    'button',
    {
      class: 'run-output',
      title: kind,
      'aria-label': view.label,
      'data-result-key': routineOutputKey(output),
      on: {
        click: (event: MouseEvent) => {
          event.stopPropagation();
          onOpen(view);
        },
      },
    },
    icon(kindDef(output.artifactType).icon, 13),
    h('span', { class: 'no-translate' }, view.label)
  );
  return button;
}

export interface RecordedOutputStripOptions {
  /** Output buttons are absent for collapsed, loading and unavailable strips. */
  onOpen?: (view: RoutineOutputView) => void;
  /** Agent bars start with four; Today starts collapsed and reveals all on demand. */
  compact?: boolean;
  expanded?: boolean;
  onToggle?: () => void;
  toggleKey?: string;
  moreLabel?: string;
  lessLabel?: string;
  /** Show a disclosure even when there are no hidden items (Today's collapsed row). */
  toggleWhenCollapsed?: boolean;
}

/** A strip of sibling buttons, with an optional in-place disclosure. */
export function recordedOutputStrip(views: readonly RoutineOutputView[], options: RecordedOutputStripOptions): HTMLElement {
  const compact = options.compact === true;
  const shown = compact && !options.expanded ? views.slice(0, COMPACT_ROUTINE_OUTPUT_LIMIT) : views;
  const hidden = compact && !options.expanded ? views.slice(COMPACT_ROUTINE_OUTPUT_LIMIT) : [];
  const open = options.onOpen ?? (() => undefined);
  const row = h(
    'div',
    { class: 'run-outputs' },
    shown.map((view) => recordedOutputButton(view, open))
  );
  const canToggle = Boolean(options.onToggle) && (hidden.length > 0 || options.expanded || options.toggleWhenCollapsed);
  if (canToggle) {
    const label = options.expanded ? (options.lessLabel ?? 'Less') : hidden.length ? plural(hidden.length, { one: '{0} more', other: '{0} more' }) : (options.moreLabel ?? 'More results');
    const toggle = h(
      'button',
      {
        class: 'run-output more',
        'aria-expanded': String(Boolean(options.expanded)),
        'data-result-key': options.toggleKey ?? 'more',
        on: {
          click: (event: MouseEvent) => {
            event.stopPropagation();
            options.onToggle?.();
          },
        },
      },
      label
    );
    row.append(toggle);
  }
  return row;
}
