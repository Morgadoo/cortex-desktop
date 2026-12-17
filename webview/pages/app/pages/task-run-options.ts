/** A scheduled task's advanced run options in its editor (R6.19). */
import type { RunPolicy } from '../core/api';
import { h } from '../ui/h';

/** A task's run options when it has none yet (the backend's `RunPolicy::default`). */
export const DEFAULT_POLICY: RunPolicy = { missed: { kind: 'within', hours: 24 }, onApproval: 'pause', waitHours: 24, keepAwake: false };

/**
 * The editor's advanced run options (R6.19): missed runs, what a run does when it needs
 * approval, how long it waits, and keeping the computer awake. Shown with advanced options on.
 */
export function runOptions(current: RunPolicy): { el: HTMLElement; read: () => RunPolicy } {
  const missed = h(
    'select',
    { class: 'input' },
    h('option', { value: 'within', selected: current.missed.kind === 'within' }, 'Once, if missed by less than…'),
    h('option', { value: 'once', selected: current.missed.kind === 'once' }, 'Once, however long ago'),
    h('option', { value: 'skip', selected: current.missed.kind === 'skip' }, 'Don’t recover')
  );
  const within = h('input', { class: 'input', type: 'number', min: 1, max: 720, value: String(current.missed.kind === 'within' ? current.missed.hours : 24) });
  const withinField = h('div', {}, h('label', { class: 'field-label' }, 'Hours'), within);
  const showWithin = () => (withinField.hidden = missed.value !== 'within');
  missed.addEventListener('change', showWithin);
  showWithin();
  const onApproval = h(
    'select',
    { class: 'input' },
    h('option', { value: 'pause', selected: current.onApproval === 'pause' }, 'Pause and notify me'),
    h('option', { value: 'refuse', selected: current.onApproval === 'refuse' }, 'Refuse and continue')
  );
  const wait = h('input', { class: 'input', type: 'number', min: 1, max: 168, value: String(current.waitHours) });
  const keepAwake = h('input', { type: 'checkbox', class: 'switch', checked: current.keepAwake });
  const hours = (input: HTMLInputElement, max: number, fallback: number) => Math.min(max, Math.max(1, Math.round(Number(input.value)) || fallback));
  const el = h(
    'div',
    { class: 'task-run-options' },
    h('div', { class: 'section-title' }, 'Advanced'),
    h(
      'div',
      { class: 'freq-row' },
      h('div', { class: 'grow' }, h('label', { class: 'field-label', title: 'When the computer was off or asleep at its time. It runs at most once, however many times were missed.' }, 'Recover missed runs'), missed),
      withinField
    ),
    h(
      'div',
      { class: 'freq-row' },
      h('div', { class: 'grow' }, h('label', { class: 'field-label' }, 'When a run needs approval'), onApproval),
      h('div', {}, h('label', { class: 'field-label', title: 'After this, a paused run stops.' }, 'Wait for an answer (hours)'), wait)
    ),
    h('div', { class: 'setting-row' }, h('div', {}, h('strong', {}, 'Keep the computer awake while it runs'), h('small', { class: 'muted' }, 'Not while it waits for you. On Windows this does nothing yet.')), keepAwake)
  );
  const read = (): RunPolicy => ({
    missed: missed.value === 'within' ? { kind: 'within', hours: hours(within, 720, 24) } : missed.value === 'once' ? { kind: 'once' } : { kind: 'skip' },
    onApproval: onApproval.value === 'refuse' ? 'refuse' : 'pause',
    waitHours: hours(wait, 168, 24),
    keepAwake: keepAwake.checked,
  });
  return { el, read };
}
