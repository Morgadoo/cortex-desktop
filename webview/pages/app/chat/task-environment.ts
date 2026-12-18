/**
 * A code task's environment in its Code header's ⋯ menu (R3.5): "Preparar" while the repository's
 * setup waits, Executar and Testes from its `cortex.json`, and the dialog that shows every command
 * before the user approves them for the repository. The backend refuses unapproved commands
 * too; this page only asks and starts them in the task's terminal.
 */
import { h } from '../ui/h';
import { modal, toast } from '../ui/overlay';
import { call, invoke } from '../core/call';
import type { TaskCommand, TaskEnvironmentView } from '../core/generated/ipc';

/** A task chat's environment, or null for any other chat (or when it cannot be read). */
export function loadEnvironment(conversationId: string): Promise<TaskEnvironmentView | null> {
  return invoke<TaskEnvironmentView | null>('chat_task_environment', { conversationId }).catch(() => null);
}

/** The ports as the task's processes see them: `PORT=24000 · CORTEX_PORT_API=24001`. */
export function portsText(view: TaskEnvironmentView): string {
  return view.variables.map((v) => `${v.name}=${v.port}`).join(' · ');
}

/** Shows the repository's commands and asks the user to approve them; true once approved. */
function approve(view: TaskEnvironmentView): Promise<boolean> {
  const config = view.environment.config;
  let ok = false;
  if (!config || !view.environment.configHash) return Promise.resolve(false);
  const row = (label: string, commands: string[]) => (commands.length ? h('div', { class: 'task-env-row' }, h('strong', {}, label), h('pre', { class: 'task-env-commands no-translate' }, commands.join('\n'))) : null);
  return modal((close) =>
    h(
      'div',
      { class: 'dialog-small task-env-dialog' },
      h('h2', {}, "Run this repository's commands?"),
      h(
        'p',
        { class: 'muted' },
        "These commands come from the repository's cortex.json and run in this task's folder on your computer, outside the task's sandbox and with the network, for example to install its dependencies. Approve them only if you trust this repository."
      ),
      row('Setup', config.setup),
      row('Run', config.run ? [config.run] : []),
      row('Tests', config.test ? [config.test] : []),
      view.variables.length ? h('p', { class: 'muted' }, 'Ports for this task:', ' ', h('code', { class: 'no-translate' }, portsText(view))) : null,
      view.environment.hidden.length
        ? h('p', { class: 'muted' }, "Given to these commands as variables, kept outside the task's folder and away from the assistant:", ' ', h('code', { class: 'no-translate' }, view.environment.hidden.join(', ')))
        : null,
      h('p', { class: 'muted' }, 'Approving covers these commands, not the code they run: the assistant can change files such as package.json or a Makefile in this task before you press Run or Tests.'),
      h('p', { class: 'muted' }, 'If cortex.json changes, you will be asked again.'),
      h(
        'div',
        { class: 'dialog-actions' },
        h('button', { class: 'btn btn-secondary', on: { click: close } }, 'Cancel'),
        h(
          'button',
          {
            class: 'btn btn-primary',
            on: {
              click: () => {
                ok = true;
                close();
              },
            },
          },
          'Approve and run'
        )
      )
    )
  ).then(async () => {
    if (!ok) return false;
    await call('chat_task_approve', { taskId: view.taskId, configHash: view.environment.configHash }).catch(() => undefined);
    return true;
  });
}

/** Starts one of the task's commands, after asking when the repository's commands are not approved yet. */
async function runCommand(conversationId: string, view: TaskEnvironmentView, command: TaskCommand, done: () => void) {
  if (!view.approved && !(await approve(view))) return;
  try {
    await call<string>('chat_task_command', { conversationId, command });
  } catch {
    // Already shown.
  }
  done();
}

/** Builds one entry of the header's ⋯ menu (it closes the menu, then runs). */
type MenuItem = (icon: string, label: string, run: () => void) => HTMLElement;

/** The ⋯ menu's run group for a task chat: Preparar, Executar and Testes, as configured, and why cortex.json was not used. */
export function environmentItems(conversationId: string, view: TaskEnvironmentView, item: MenuItem, done: () => void): HTMLElement[] {
  const config = view.environment.config;
  const problem = view.environment.problem;
  const items: HTMLElement[] = [];
  const titled = (el: HTMLElement, title: string) => {
    el.title = title;
    return el;
  };
  if (config && view.environment.setup === 'waiting') {
    items.push(
      titled(
        item('download', 'Prepare', () => void runCommand(conversationId, view, 'setup', done)),
        config.setup.join(' && ')
      )
    );
  }
  if (config?.run) {
    items.push(
      titled(
        item('play', 'Run', () => void runCommand(conversationId, view, 'run', done)),
        config.run
      )
    );
  }
  if (config?.test) {
    items.push(
      titled(
        item('check', 'Tests', () => void runCommand(conversationId, view, 'test', done)),
        config.test
      )
    );
  }
  if (problem) {
    items.push(
      titled(
        item('file', 'cortex.json', () => toast(problem, 'error')),
        problem
      )
    );
  }
  return items;
}
