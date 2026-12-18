/**
 * How far one turn of a code task may go (change `dogfood-fixes-1`): model steps, cost and time.
 * A code task reads a whole repository before it writes, so its turns get far more steps than a
 * chat's 24; the cost and the time caps stop a long run before it gets dear. Zero turns a cap off.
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

export async function taskTurnLimitsRow(): Promise<HTMLElement> {
  const saved = await invoke<TaskSettings>('chat_task_settings');
  const save = async (change: Partial<TurnLimits>) => {
    const current = await invoke<TaskSettings>('chat_task_settings');
    const now = await call<TaskSettings>('chat_task_set_settings', { settings: { ...current, turnLimits: { ...current.turnLimits, ...change } } }).catch(shown);
    if (now) toast('Saved.');
  };
  const limits = saved.turnLimits;
  const field = (label: string, input: HTMLElement) => h('label', { class: 'row-inline' }, h('span', { class: 'muted' }, label), input);
  const controls = h(
    'div',
    { class: 'row-inline' },
    field(
      'Steps',
      limitInput('Steps', limits.maxSteps, '10', 1, (n) => void save({ maxSteps: n }))
    ),
    field(
      'Cost (USD)',
      limitInput('Cost (USD)', limits.maxCostCents, '0.5', 100, (n) => void save({ maxCostCents: n }))
    ),
    field(
      'Minutes',
      limitInput('Minutes', limits.maxMinutes, '5', 1, (n) => void save({ maxMinutes: n }))
    )
  );
  return row(
    'Limits of a code task’s turn',
    'When a turn reaches one of them, the assistant stops and says what is left; ask it to continue. A chat outside a task stops after 24 steps. Zero turns the cost or the time limit off.',
    controls
  );
}
