/**
 * A task list on the page (roadmap R4.9, design D8 of `project-tasks`): the project page's Tasks
 * tab, and the person's own list on the Projects page. On top the next step (or a suggestion of
 * one to accept); a field that adds a task with Enter; what Cortex proposed, to review; the open
 * tasks, each with a tick (Space toggles) and details that Enter opens (note, due day, reminder,
 * next step, delete); the done ones folded. ↑ and ↓ move between tasks. Task text is shown as
 * plain text. A reminder only notifies: nothing here starts the assistant.
 */
import { api, type ProjectTask, type TaskEdit, type TaskList } from '../core/api';
import { reported } from '../core/call';
import { nextRunLabel } from '../core/clock';
import { interfaceLanguage } from '../core/i18n';
import { plural } from '../core/plural';
import { delegate } from './project-delegate';
import { openProject } from '../core/project-page';
import { navigate, state } from '../core/state';
import { dueLabel, groups, localDay, openCount, overdue, parseDay, parseTime, quickReminders, refusalText, remindAt, remindLabel, type TaskGroups } from '../core/tasks';
import { UNDO_MS } from '../core/undo';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { popover, undoToast } from '../ui/overlay';
import { reviewBox } from '../ui/review-box';
import { button } from '../ui/ui';
import type { PanelContext, ProjectPanel } from './project-panels';

export interface TaskListOptions {
  /** The project's id; empty for the person's own list. */
  projectId: string;
  /** Told the number of open tasks whenever the list is read. */
  onCount?: (open: number) => void;
  /** The sentence an empty list teaches with. */
  empty: string;
}

/** What names a control of a task, so the focus returns to it after a redraw. Not interface text. */
const focusKey = (part: string, id: string) => [part, id].join(':');
const detailsId = (id: string) => ['ptask-details', id].join('-');

/** The muted line under a task's title: next step, due day, reminder, note. */
function meta(task: ProjectTask, isNext: boolean): HTMLElement | null {
  const language = interfaceLanguage();
  const late = overdue(task);
  const parts = [
    isNext ? h('span', { class: 'ptask-next-mark' }, icon('star', 12), 'Next step') : null,
    task.due ? h('span', { class: late ? 'ptask-due overdue' : 'ptask-due' }, icon('calendar', 12), late ? h('strong', {}, 'Overdue') : null, h('span', {}, dueLabel(task.due, language))) : null,
    task.remindAt && task.status === 'open'
      ? h(
          'span',
          { class: 'ptask-remind', title: task.remindedAt ? 'You were reminded' : 'You get a notification at this time' },
          icon(task.remindedAt ? 'check' : 'bell', 12),
          task.remindedAt ? h('span', {}, 'Reminded') : null,
          h('span', {}, remindLabel(task.remindAt, language))
        )
      : null,
    task.note ? h('span', { class: 'ptask-has-note' }, icon('edit', 12), 'Note') : null,
  ].filter(Boolean);
  return parts.length ? h('div', { class: 'ptask-meta muted' }, parts) : null;
}

/** A list of tasks: its element and what redraws it when the lists change. */
export function taskList(opts: TaskListOptions): ProjectPanel {
  const id = opts.projectId;
  const el = h('div', { class: 'ptask-list-panel' });
  let list: TaskList | null = null;
  let seen = state.tasks.get(id) ?? 0;
  /** The task whose details are open. */
  let openId: string | null = state.view.kind === 'project' && state.view.id === id ? (state.view.taskId ?? null) : null;
  let showDone = false;
  let target = state.view.kind === 'project' && state.view.id === id ? state.view.taskId : undefined;

  const set = (next: TaskList) => {
    list = next;
    seen = state.tasks.get(id) ?? seen;
    render();
  };
  const run = async (work: Promise<TaskList>): Promise<boolean> => {
    try {
      set(await reported(work, refusalText));
      return true;
    } catch {
      return false; // Already shown.
    }
  };
  const load = () => run(api.projectTasks(id));

  const input = h('input', { class: 'input ptask-add-input', placeholder: 'Add a task and press Enter', 'aria-label': 'A new task', 'data-focus': 'add' });
  const add = async () => {
    const title = input.value.trim();
    if (!title) return;
    input.value = '';
    if (!(await run(api.addTask(id, title)))) input.value = title;
    input.focus();
  };
  input.addEventListener('keydown', (e) => {
    if (e.key === 'Enter') void add();
  });

  const remove = async (task: ProjectTask) => {
    if (!(await run(api.removeTask(id, task.id)))) return;
    undoToast('Task deleted', () => void run(api.restoreTask(id, task)), UNDO_MS);
  };
  const edit = (task: ProjectTask, change: TaskEdit) => void run(api.editTask(id, task.id, change));

  /** The fields that open under a task. */
  const details = (task: ProjectTask, isNext: boolean): HTMLElement => {
    const note = h('textarea', { class: 'input textarea ptask-note', rows: 2, placeholder: 'Note', 'aria-label': 'Note', 'data-focus': focusKey('note', task.id) });
    note.value = task.note;
    note.addEventListener('change', () => note.value.trim() !== task.note && edit(task, { note: note.value }));
    const due = h('input', { class: 'input small', type: 'date', value: task.due ?? '', placeholder: 'dd/mm/yyyy', 'aria-label': 'Due day', 'data-focus': focusKey('due', task.id) });
    due.addEventListener('change', () => {
      const day = due.value.trim() ? parseDay(due.value) : null;
      if (due.value.trim() && !day) return due.classList.add('invalid');
      if (day !== task.due) edit(task, { due: day });
    });
    const at = task.remindAt ? new Date(task.remindAt) : null;
    const pad = (n: number) => String(n).padStart(2, '0');
    const day = h('input', { class: 'input small', type: 'date', value: at ? localDay(at) : '', placeholder: 'dd/mm/yyyy', 'aria-label': 'Reminder day', 'data-focus': focusKey('rday', task.id) });
    const time = h('input', { class: 'input small', type: 'time', value: at ? `${pad(at.getHours())}:${pad(at.getMinutes())}` : '', placeholder: 'hh:mm', 'aria-label': 'Reminder time', 'data-focus': focusKey('rtime', task.id) });
    const remind = () => {
      // Both fields make a reminder: a day alone waits for its time (nine by default once left).
      const d = day.value.trim() ? parseDay(day.value) : null;
      const t = time.value.trim() ? parseTime(time.value) : null;
      day.classList.toggle('invalid', Boolean(day.value.trim()) && !d);
      time.classList.toggle('invalid', Boolean(time.value.trim()) && !t);
      if (!d || !t) return;
      const next = remindAt(d, t);
      if (!task.remindAt || Date.parse(next) !== Date.parse(task.remindAt)) edit(task, { remindAt: next });
    };
    day.addEventListener('change', () => {
      if (day.value.trim() && !time.value.trim()) time.value = '09:00';
      remind();
    });
    time.addEventListener('change', () => {
      if (time.value.trim() && !day.value.trim()) day.value = localDay(new Date());
      remind();
    });
    const quick = quickReminders().map((q) => button({ variant: 'secondary', size: 'sm', label: q.id === 'hour' ? 'In 1 hour' : nextRunLabel(q.at), onClick: () => edit(task, { remindAt: q.at }) }));
    return h(
      'div',
      { class: 'ptask-details', id: detailsId(task.id) },
      note,
      h(
        'div',
        { class: 'ptask-fields' },
        h('label', { class: 'ptask-field' }, h('span', { class: 'field-label' }, 'Due'), due),
        h('div', { class: 'ptask-field', role: 'group', 'aria-label': 'Reminder' }, h('span', { class: 'field-label' }, 'Reminder'), h('span', { class: 'ptask-field-pair' }, day, time))
      ),
      h('div', { class: 'ptask-quick' }, quick, task.remindAt ? button({ variant: 'subtle', size: 'sm', label: 'No reminder', onClick: () => edit(task, { remindAt: null }) }) : null),
      h('p', { class: 'muted ptask-hint' }, 'A reminder shows a notification on this computer at that time. Nothing else runs.'),
      h(
        'div',
        { class: 'ptask-actions' },
        task.decisionId ? button({ label: 'Decisions', size: 'sm', onClick: () => openProject(id, 'decisions', { tab: 'decisions', key: task.decisionId!, excerpts: [] }) }) : null,
        state.conversations
          .filter((c) => c.runStart?.attribution?.projectId === id && c.runStart.attribution.projectTaskId === task.id)
          .map((c) => button({ label: c.confidential ? 'Confidential chat' : c.title || 'Open', size: 'sm', onClick: () => navigate({ kind: 'chat', id: c.id }) })),
        id
          ? button({
              label: 'Delegate',
              size: 'sm',
              onClick: (e) => {
                const p = state.projects.find((p) => p.id === id);
                if (!p) return;
                const agents = state.agents.filter((a) => p.agentIds.includes(a.id));
                if (!agents.length) return openProject(id, 'agents');
                const close = popover(
                  e.currentTarget as HTMLElement,
                  h(
                    'div',
                    { class: 'menu' },
                    agents.map((a) =>
                      h(
                        'button',
                        {
                          class: 'menu-item',
                          on: {
                            click: () => {
                              close();
                              void delegate(p, a, task.title, task.id);
                            },
                          },
                        },
                        a.name
                      )
                    )
                  )
                );
              },
            })
          : null,
        isNext
          ? button({ variant: 'secondary', size: 'sm', label: 'Not the next step', onClick: () => void run(api.setNextTask(id, null)) })
          : button({ variant: 'secondary', size: 'sm', icon: 'star', label: 'Make it the next step', onClick: () => void run(api.setNextTask(id, task.id)) }),
        button({ variant: 'subtle', size: 'sm', icon: 'trash', label: 'Delete', onClick: () => void remove(task) })
      )
    );
  };

  const row = (task: ProjectTask, isNext: boolean): HTMLElement => {
    const done = task.status === 'done';
    const open = openId === task.id && !done;
    const check = h('input', { type: 'checkbox', class: 'ptask-check', checked: done, 'aria-label': done ? `Done: ${task.title}` : `Mark as done: ${task.title}`, 'data-focus': focusKey('check', task.id), 'data-nav': 'check' });
    check.addEventListener('change', () => void run(api.setTaskDone(id, task.id, check.checked)));
    const main = done
      ? h('div', { class: 'ptask-main' }, h('span', { class: 'ptask-title' }, task.title))
      : h(
          'button',
          {
            type: 'button',
            class: 'ptask-main',
            'aria-expanded': String(open),
            'aria-controls': detailsId(task.id),
            'data-focus': focusKey('main', task.id),
            'data-nav': 'main',
            on: {
              click: () => {
                openId = open ? null : task.id;
                render();
              },
            },
          },
          h('span', { class: 'ptask-title' }, task.title),
          meta(task, isNext)
        );
    return h('li', { class: `ptask-row${done ? ' done' : ''}${isNext ? ' next' : ''}${open ? ' open' : ''}`, 'data-task-id': task.id }, h('div', { class: 'ptask-line' }, check, main), open ? details(task, isNext) : null);
  };

  /** The next step, or a suggestion of one with its two answers. */
  const nextStep = (g: TaskGroups): HTMLElement | null => {
    if (g.next) {
      const t = g.next;
      return h(
        'section',
        { class: 'ptask-next', 'aria-label': 'Next step' },
        h('div', { class: 'ptask-next-label' }, icon('star', 14), 'Next step'),
        h('div', { class: 'ptask-next-body' }, h('strong', { class: 'ptask-next-title' }, t.title), meta(t, false)),
        button({ variant: 'primary', size: 'sm', icon: 'check', label: 'Mark as done', onClick: () => void run(api.setTaskDone(id, t.id, true)) })
      );
    }
    if (!g.suggested) return null;
    const t = g.suggested;
    const fromCortex = g.suggestedBy === 'cortex';
    return h(
      'section',
      { class: 'ptask-next suggested', 'aria-label': 'Suggested next step' },
      h('div', { class: 'ptask-next-label' }, icon(fromCortex ? 'sparkle' : 'star', 14), fromCortex ? 'Cortex suggests as the next step' : 'No next step chosen. Maybe this one?'),
      h('div', { class: 'ptask-next-body' }, h('strong', { class: 'ptask-next-title' }, t.title), meta(t, false)),
      h(
        'div',
        { class: 'ptask-next-actions' },
        button({ variant: 'secondary', size: 'sm', icon: 'star', label: 'Yes, this one', onClick: () => void run(api.setNextTask(id, t.id)) }),
        // The page's own hint is stored nowhere, so there is nothing to dismiss.
        fromCortex ? button({ variant: 'subtle', size: 'sm', label: 'Not now', onClick: () => void run(api.setNextTask(id, null)) }) : null
      )
    );
  };

  function render() {
    if (!list) {
      clear(el, h('p', { class: 'muted' }, 'Loading…'));
      return;
    }
    const focused = (document.activeElement as HTMLElement | null)?.dataset?.focus;
    const keep = el.contains(document.activeElement) ? focused : undefined;
    // Where the focus was among its like (ticks or titles): a task ticked with Space leaves the
    // list, and the focus goes to the one that takes its place, not back to the page.
    const nav = keep ? (document.activeElement as HTMLElement).dataset.nav : undefined;
    const at = nav ? [...el.querySelectorAll(`[data-nav="${nav}"]`)].indexOf(document.activeElement as HTMLElement) : -1;
    const g = groups(list);
    if (target) showDone = g.done.some((t) => t.id === target);
    opts.onCount?.(openCount(list));
    const review = reviewBox({
      title: 'To review',
      intro: 'Cortex suggested these tasks in a chat. They enter the list only when you accept them.',
      items: g.proposed.map((t) => ({ id: t.id, text: t.title, meta: t.due ? dueLabel(t.due, interfaceLanguage()) : undefined })),
      onAccept: (item, text) =>
        void (async () => {
          if (!(await run(api.reviewTasks(id, [item.id], [])))) return;
          if (text?.trim() && text.trim() !== item.text) await run(api.editTask(id, item.id, { title: text }));
        })(),
      onDecline: (item) => void run(api.reviewTasks(id, [], [item.id])),
    });
    const nothing = !g.open.length && !g.done.length && !g.proposed.length;
    const doneToggle = g.done.length
      ? h(
          'button',
          {
            type: 'button',
            class: 'ptask-done-toggle',
            'aria-expanded': String(showDone),
            'data-focus': 'done-toggle',
            on: {
              click: () => {
                showDone = !showDone;
                render();
              },
            },
          },
          icon(showDone ? 'chevron' : 'chevronRight', 14),
          plural(g.done.length, { one: '{0} done', other: '{0} done' })
        )
      : null;
    clear(
      el,
      nextStep(g),
      h('div', { class: 'ptask-add' }, input),
      review,
      nothing ? h('p', { class: 'muted ptask-empty' }, opts.empty) : null,
      g.open.length
        ? h(
            'ul',
            { class: 'ptask-rows', 'aria-label': 'Tasks to do' },
            g.open.map((t) => row(t, t.id === g.next?.id))
          )
        : null,
      doneToggle,
      showDone && g.done.length
        ? h(
            'ul',
            { class: 'ptask-rows ptask-rows-done', 'aria-label': 'Tasks done' },
            g.done.map((t) => row(t, false))
          )
        : null
    );
    if (target) {
      const row = el.querySelector<HTMLElement>(`[data-task-id="${CSS.escape(target)}"]`);
      target = undefined;
      row?.querySelector<HTMLElement>('[data-nav=check]')?.focus();
    }
    if (!keep) return;
    const same = el.querySelector<HTMLElement>(`[data-focus="${CSS.escape(keep)}"]`);
    if (same) return same.focus();
    const like = nav ? [...el.querySelectorAll<HTMLElement>(`[data-nav="${nav}"]`)] : [];
    (like[Math.min(at, like.length - 1)] ?? input).focus();
  }

  // ↑ and ↓ move along the ticks or along the titles; Escape closes the open details.
  el.addEventListener('keydown', (e) => {
    const target = e.target as HTMLElement;
    if (e.key === 'Escape' && openId && target.closest('.ptask-row')) {
      const was = openId;
      openId = null;
      e.preventDefault();
      e.stopPropagation();
      render();
      el.querySelector<HTMLElement>(`[data-focus="${CSS.escape(focusKey('main', was))}"]`)?.focus();
      return;
    }
    const nav = target.dataset?.nav;
    if (!nav || (e.key !== 'ArrowDown' && e.key !== 'ArrowUp')) return;
    const all = [...el.querySelectorAll<HTMLElement>(`[data-nav="${nav}"]`)];
    const to = all[all.indexOf(target) + (e.key === 'ArrowDown' ? 1 : -1)];
    e.preventDefault();
    if (to) to.focus();
    else if (e.key === 'ArrowUp') input.focus();
  });
  input.addEventListener('keydown', (e) => {
    if (e.key === 'ArrowDown') el.querySelector<HTMLElement>('[data-nav="check"]')?.focus();
  });

  render();
  void load();
  return {
    el,
    dirty: () => !!input.value.trim(),
    update() {
      const stamp = state.tasks.get(id) ?? 0;
      if (stamp !== seen) {
        seen = stamp;
        void load();
      }
    },
  };
}

export async function tasksCount(ctx: PanelContext): Promise<number> {
  return openCount(await api.projectTasks(ctx.projectId));
}

/** The project page's Tasks tab. */
export function tasksPanel(ctx: PanelContext): ProjectPanel {
  const panel = taskList({
    projectId: ctx.projectId,
    onCount: (n) => ctx.setCount('tasks', n),
    empty: 'Write what there is to do, or ask in a chat of this project: “turn this into tasks”.',
  });
  panel.el.classList.add('project-tasks');
  return panel;
}
