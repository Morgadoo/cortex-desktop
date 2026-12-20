/**
 * What the assistant did to a task list, in the answer (roadmap R4.9, design D4 of
 * `project-tasks`): a line for a task it added, completed, changed or deleted, with Undo while
 * the change still stands; and the tasks it proposed as a card, each with a tick, that enter the
 * list only when the person adds them. Lines and card read the list as it is now and again when
 * it changes, so neither a chat opened again nor one left open offers a stale Undo. Task text is shown as plain text.
 */
import { api, type Part, type TaskList } from '../core/api';
import { reported } from '../core/call';
import { interfaceLanguage } from '../core/i18n';
import { plural } from '../core/plural';
import { openProject } from '../core/project-page';
import { navigate, state, subscribe } from '../core/state';
import { dueLabel, OWN_LIST, proposalStates, refusalText, remindLabel, todoResult, undoOf, type TodoResult, type ToolTask } from '../core/tasks';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { button } from '../ui/ui';

type ToolPart = Extract<Part, { kind: 'tool' }>;

/** The task tools whose calls stand in the answer; `list_todos` is ordinary activity. */
export const TODO_TOOLS = ['add_todo', 'complete_todo', 'update_todo', 'propose_todos', 'delete_todo'];

/** Each list as last read, with the `tasks` stamp it was read at: one read per change, however many cards show. */
const lists = new Map<string, { stamp: number; list: Promise<TaskList | null> }>();

function listNow(id: string): Promise<TaskList | null> {
  const stamp = state.tasks.get(id) ?? 0;
  const had = lists.get(id);
  if (had && had.stamp === stamp) return had.list;
  const list = api.projectTasks(id).catch(() => null);
  lists.set(id, { stamp, list });
  return list;
}

/**
 * Draws a card now and again whenever its list changes, for as long as the card is on the page:
 * the transcript keeps a finished answer's elements, so the card follows the list itself.
 */
function follow(el: HTMLElement, list: string, draw: () => void) {
  let stamp = state.tasks.get(list) ?? 0;
  let shown = false;
  let waited = 0;
  const stop = subscribe(() => {
    if (el.isConnected) shown = true;
    // Off the page again, or never put on it: nothing left to follow.
    else if (shown || ++waited > 30) return void stop();
    const now = state.tasks.get(list) ?? 0;
    if (now === stamp) return;
    stamp = now;
    draw();
  });
  draw();
}

/** Opens the list a card is about: the project's Tasks tab, or the Projects page for the person's own. */
function openList(id: string) {
  if (id === OWN_LIST) navigate({ kind: 'page', page: 'projects' });
  else openProject(id, 'tasks');
}

/** The due day and reminder of a task, as the muted end of its line. */
function when(task: ToolTask): HTMLElement[] {
  const language = interfaceLanguage();
  return [task.due ? h('span', { class: 'todo-when' }, icon('calendar', 12), dueLabel(task.due, language)) : null, task.remindAt ? h('span', { class: 'todo-when' }, icon('bell', 12), remindLabel(task.remindAt, language)) : null].filter(
    (e): e is HTMLElement => e !== null
  );
}

const PENDING: Record<string, string> = {
  add_todo: 'Adding a task…',
  complete_todo: 'Updating a task…',
  update_todo: 'Updating a task…',
  propose_todos: 'Suggesting tasks…',
  delete_todo: 'Deleting a task…',
};

const FAILED: Record<string, string> = {
  add_todo: 'The task was not added',
  complete_todo: 'The task was not changed',
  update_todo: 'The task was not changed',
  propose_todos: 'No tasks were suggested',
  delete_todo: 'The task was not deleted',
};

/** The sentence of a finished change. */
function sentence(part: ToolPart, result: TodoResult): string {
  const title = result.task?.title ?? '';
  switch (part.name) {
    case 'add_todo':
      return result.task?.remindAt ? `Reminder added: ${title}` : `Task added: ${title}`;
    case 'complete_todo':
      return part.arguments.done === false ? `Task opened again: ${title}` : `Task done: ${title}`;
    case 'delete_todo':
      return `Task deleted: ${result.deleted ?? ''}`;
    default:
      return result.suggestedNext ? `Suggested as the next step: ${title}` : `Task changed: ${title}`;
  }
}

/** A line for one task the assistant added, completed, changed or deleted. */
function line(part: ToolPart, result: TodoResult): HTMLElement {
  const actions = h('span', { class: 'todo-actions' });
  const text = h('button', { type: 'button', class: 'todo-text', title: 'Open the tasks', on: { click: () => openList(result.list) } }, h('span', { class: 'no-wrap-title' }, sentence(part, result)));
  const el = h('div', { class: 'todo-line', 'data-todo': part.name }, icon(part.name === 'delete_todo' ? 'trash' : result.suggestedNext ? 'star' : 'checkCircle', 14), text, result.task ? when(result.task) : null, actions);
  const act = async (work: Promise<TaskList>) => {
    try {
      await reported(work, refusalText);
    } catch {
      /* Already shown. */
    }
  };
  const task = result.task;
  if (!task) return el;
  const draw = () =>
    void listNow(result.list).then((list) => {
      if (!list) return;
      const id = task.id;
      const undo = undoOf(part.name, result, list);
      const gone = part.name === 'add_todo' && !list.tasks.some((t) => t.id === id);
      el.classList.toggle('undone', gone);
      if (gone) clear(actions, h('span', { class: 'muted' }, 'Undone'));
      else if (undo) clear(actions, button({ variant: 'subtle', size: 'sm', icon: 'undo', label: 'Undo', onClick: () => void act(undo === 'remove' ? api.removeTask(result.list, id) : api.setTaskDone(result.list, id, false)) }));
      else if (result.suggestedNext && list.suggestedNext === id) clear(actions, button({ variant: 'subtle', size: 'sm', icon: 'star', label: 'Yes, this one', onClick: () => void act(api.setNextTask(result.list, id)) }));
      else clear(actions);
    });
  follow(el, result.list, draw);
  return el;
}

/** The tasks `propose_todos` filed: ticks and "Add", then what became of them. */
function proposals(result: TodoResult): HTMLElement {
  const el = h('section', { class: 'todo-proposals', 'aria-label': 'Suggested tasks' }, h('p', { class: 'muted' }, 'Loading…'));
  const open = button({ variant: 'subtle', size: 'sm', label: 'Open the tasks', onClick: () => openList(result.list) });
  follow(el, result.list, () => void listNow(result.list).then((list) => fillProposals(el, result, list, open)));
  return el;
}

/** The card's content for the list as it is now. */
function fillProposals(el: HTMLElement, result: TodoResult, list: TaskList | null, open: HTMLElement) {
  if (!list) return clear(el, h('p', { class: 'muted' }, 'The tasks could not be read.'));
  const { waiting, added, declined } = proposalStates(result, list);
  if (!waiting.length) {
    const summary = added.length ? plural(added.length, { one: '{0} task added to the list', other: '{0} tasks added to the list' }) : 'No task was added';
    clear(
      el,
      h(
        'div',
        { class: 'todo-line' },
        icon(added.length ? 'checkCircle' : 'close', 14),
        h('span', {}, summary),
        declined && added.length ? h('span', { class: 'muted' }, plural(declined, { one: '{0} left out', other: '{0} left out' })) : null,
        h('span', { class: 'todo-actions' }, open)
      )
    );
    return;
  }
  const ticks = new Map(waiting.map((t) => [t.id, true]));
  const chosen = () => waiting.filter((t) => ticks.get(t.id)).map((t) => t.id);
  const actions = h('div', { class: 'todo-proposals-actions' });
  // The button counts the ticks, so it is drawn again when one changes.
  const label = () => {
    const n = chosen().length;
    const add = button({ variant: 'primary', size: 'sm', icon: 'plus', label: plural(n, { one: 'Add {0} task', other: 'Add {0} tasks' }), onClick: () => void review(chosen()) });
    add.disabled = n === 0;
    clear(actions, add, button({ variant: 'subtle', size: 'sm', label: 'Add none', onClick: () => void review([]) }));
  };
  const review = async (accept: string[]) => {
    const decline = waiting.map((t) => t.id).filter((id) => !accept.includes(id));
    try {
      await reported(api.reviewTasks(result.list, accept, decline), refusalText);
    } catch {
      /* Already shown. */
    }
  };
  label();
  clear(
    el,
    h('div', { class: 'todo-proposals-head' }, icon('sparkle', 14), h('strong', {}, 'Suggested tasks'), h('span', { class: 'muted' }, 'They enter the list only when you add them.')),
    h(
      'ul',
      { class: 'todo-proposal-list' },
      waiting.map((t) => {
        const check = h('input', { type: 'checkbox', class: 'ptask-check', checked: true, id: ['todo-proposal', t.id].join('-') });
        check.addEventListener('change', () => {
          ticks.set(t.id, check.checked);
          label();
        });
        return h(
          'li',
          {},
          check,
          h('label', { for: ['todo-proposal', t.id].join('-') }, h('span', { class: 'no-translate' }, t.title), t.due ? h('span', { class: 'todo-when' }, icon('calendar', 12), dueLabel(t.due, interfaceLanguage())) : null)
        );
      })
    ),
    actions
  );
}

/** One call of a task tool, as it stands in the answer. */
export function renderTodo(part: ToolPart): HTMLElement {
  if (part.output === null) return h('div', { class: 'todo-line pending' }, icon('wait', 14), h('span', {}, PENDING[part.name] ?? 'Updating a task…'));
  const result = part.isError ? null : todoResult(part.output);
  if (!result) {
    // Why, in the person's language when the tool named its refusal; its other words are for the model.
    const why = refusalText(part.output);
    return h('div', { class: 'todo-line error' }, icon('info', 14), h('span', {}, FAILED[part.name] ?? 'The task was not changed'), why ? h('span', { class: 'muted' }, why) : null);
  }
  if (part.name === 'propose_todos') return result.proposed.length ? proposals(result) : h('div', { class: 'todo-line' }, icon('info', 14), h('span', {}, 'These tasks are already in the list.'));
  return line(part, result);
}
