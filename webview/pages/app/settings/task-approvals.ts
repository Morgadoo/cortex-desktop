/** Settings → Tools and access: when Automatic asks in Code, and saving the code tasks' settings. */
import { call, invoke, shown } from '../core/call';
import type { TaskSettings, WithoutIsolation } from '../core/generated/ipc';
import { h } from '../ui/h';
import { toast } from '../ui/overlay';
import { switchInput } from '../ui/ui';
import { row } from './row';

/** Saves one change to the code tasks' settings, read fresh so the other fields are kept. */
export async function saveTaskSettings(change: Partial<TaskSettings>): Promise<TaskSettings | undefined> {
  const current = await invoke<TaskSettings>('chat_task_settings');
  return call<TaskSettings>('chat_task_set_settings', { settings: { ...current, ...change } }).catch(shown);
}

export async function askMoreRow(): Promise<HTMLElement> {
  const saved = await invoke<TaskSettings>('chat_task_settings');
  return row(
    'Ask more often',
    'In Automatic mode, ask before running commands without a sandbox and editing files in tasks where no sandbox is available.',
    switchInput(saved.askMoreOften, (askMoreOften) => void saveTaskSettings({ askMoreOften }).then((now) => now && toast('Saved.')))
  );
}

/** What Automatic does where nothing can isolate its work (change `automatic-scope`). */
export async function withoutIsolationRow(): Promise<HTMLElement> {
  const saved = await invoke<TaskSettings>('chat_task_settings');
  const labels: Record<WithoutIsolation, string> = {
    chat: 'Ask once per chat',
    never: 'Never ask in approved folders',
  };
  const select = h(
    'select',
    { class: 'input', 'aria-label': 'When work cannot be isolated' },
    (Object.keys(labels) as WithoutIsolation[]).map((value) => h('option', { value, selected: value === saved.withoutIsolation }, labels[value]))
  ) as HTMLSelectElement;
  select.addEventListener('change', () => {
    void saveTaskSettings({ withoutIsolation: select.value as WithoutIsolation }).then((now) => now && toast('Saved.'));
  });
  return row(
    'When work cannot be isolated',
    'Where nothing keeps its work apart from the rest of this computer, Automatic asks once in each chat before it changes files or runs commands. You can turn that question off for the folders you approved for Code. What deletes, sends, publishes or pays still asks.',
    select
  );
}
