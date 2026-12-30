/**
 * How far one turn of a code task may go (change `dogfood-fixes-1`): model steps, cost and time.
 * The policy also applies to interactive chats, which have their own step interval.
 */
import { h } from '../ui/h';
import { toast } from '../ui/overlay';
import { call, invoke, shown } from '../core/call';
import type { TaskSettings, TurnLimits } from '../core/generated/ipc';
import { row } from './row';

/** A number field for one limit; `scale` turns what is shown into what is stored (dollars → cents). */
function limitInput(label: string, value: number, step: string, scale: number, save: (n: number) => void): HTMLInputElement {
  const input = h('input', { class: 'input small', type: 'number', min: '0', step, value: String(value / scale), style: { width: '80px' }, 'aria-label': label }) as HTMLInputElement;
  input.addEventListener('change', () => {
    const wanted = Number(input.value);
    if (Number.isFinite(wanted) && wanted >= 0) save(Math.round(wanted * scale));
  });
  return input;
}

/** Changes one limit and keeps the others. */
export async function saveTurnLimits(change: Partial<TurnLimits>) {
  const current = await invoke<TaskSettings>('chat_task_settings');
  const now = await call<TaskSettings>('chat_task_set_settings', { settings: { ...current, turnLimits: { ...current.turnLimits, ...change } } }).catch(shown);
  if (now) toast('Saved.');
}

export async function taskTurnLimitsRow(): Promise<HTMLElement> {
  const saved = await invoke<TaskSettings>('chat_task_settings');
  const limits = saved.turnLimits;
  const policy = h('select', { class: 'input small' }, h('option', { value: 'warn' }, 'Warn and continue'), h('option', { value: 'stop' }, 'Stop and ask'));
  policy.value = limits.onLimit;
  policy.addEventListener('change', () => void saveTurnLimits({ onLimit: policy.value === 'stop' ? 'stop' : 'warn' }));
  const field = (label: string, input: HTMLElement) => h('label', { class: 'row-inline' }, h('span', { class: 'muted' }, label), input);
  const controls = h(
    'div',
    { class: 'limit-fields' },
    field('When a limit is reached:', policy),
    field(
      'Steps',
      limitInput('Steps', limits.maxSteps, '10', 1, (n) => void saveTurnLimits({ maxSteps: n }))
    ),
    field(
      'Cost (USD)',
      limitInput('Cost (USD)', limits.maxCostCents, '0.5', 100, (n) => void saveTurnLimits({ maxCostCents: n }))
    ),
    field(
      'Minutes',
      limitInput('Minutes', limits.maxMinutes, '5', 1, (n) => void saveTurnLimits({ maxMinutes: n }))
    )
  );
  const limitsRow = row(
    'Limits of a code task’s turn',
    'Zero disables a limit. Tasks always stop by 1,000 steps. With warnings, they stop sooner if they reach five times the step limit. Chats use the same choice every 24 steps.',
    controls
  );
  // Four fields do not fit beside the words.
  limitsRow.classList.add('setting-row-stacked');
  return limitsRow;
}
