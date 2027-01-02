/**
 * The Código pillar's repositories and their code tasks, listed on the Code home: add a
 * repository, start a task, open, archive or restore it, each task with its status badge. The
 * sidebar groups the same tasks by repository (`shell/code-list.ts`). Every change is one backend command: the page names a repository and a title, never a
 * folder for a chat, a branch or a permission. A task can be run by an external agent (R3.10): New
 * task offers the choice when one is available, and the task's row shows what the agent reported
 * it spent, or that the cost is unknown.
 */
import { grouped, listScope, projectLabel } from '../core/project-owners';
import { projectFilter } from '../ui/project-switcher';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { projectIcon } from '../ui/project-icon';
import { repoLabel } from '../core/repo-label';
import { button, iconButton } from '../ui/ui';
import { activity } from '../ui/activity';
import { confirmDialog, modal, popover, toast } from '../ui/overlay';
import { api } from '../core/api';
import { call, reported, shown, attempted, invoke } from '../core/call';
import { CODE_FAILURES } from './code-failures';
import { plural } from '../core/plural';
import { confidentialTasks, taskConversation, WORK_LABEL } from '../core/work-state';
import { changed, navigate, openCreatedTask, state } from '../core/state';
import type { CodeTask, Removal, Repo, CodeTaskStatus } from '../core/generated/ipc';
import { homeGroups, homeState, lastActivity } from '../pages/repo-board-model';
import { activityOf, badge, mergeDetail, noModel, setCodeTasks } from './code-status';
import { drafts, saveDraft } from './drafts';
import { notStarted } from '../core/work-state';
import { repositoryMap } from './repo-graph';
import { cleanupTask, keptMessage, looseLine, lostLines } from './task-pr';
import { askForCode } from '../settings/allowed-folders';
import { repositoryOf } from './workdir';
import { agentLine, availableAgents, defaultAgent, editRepositoryAgent, runByField, runBySelect } from './task-agent';
import { dateTime, localeOf } from '../core/locale';

/** The folder's last name, as a list shows it. */
const lastName = (path: string) => path.split(/[\\/]/).filter(Boolean).pop() ?? path;

/**
 * Archives a task after asking; work that exists nowhere else gets a second, explicit warning.
 * Resolves to whether the task was archived.
 */
export async function archiveTask(task: CodeTask): Promise<boolean> {
  const ok = await confirmDialog(
    'Archive this task?',
    [`Git removes the task folder ${lastName(task.worktree)} from its list and deletes it.`, `The branch ${task.branch} and its commits stay in the repository; restoring the task brings the folder back.`],
    'Archive'
  );
  if (!ok) return false;
  try {
    let removal = await attempted(invoke<Removal>('chat_task_archive', { taskId: task.id, confirmed: false }), CODE_FAILURES.archiveTask);
    if (removal.kind === 'atRisk') {
      const risks = [
        ...lostLines(removal.lost, task.worktree),
        removal.uncommitted
          ? plural(removal.uncommitted, {
              one: 'One file has uncommitted changes. They are kept in a snapshot in the repository, but leave the folder.',
              other: '{0} files have uncommitted changes. They are kept in a snapshot in the repository, but leave the folder.',
            })
          : null,
        ...looseLine(removal.loose, removal.branch),
        // A new branch has these too.
        removal.unpushed && !removal.loose
          ? plural(
              removal.unpushed,
              {
                one: 'One commit is not on any remote. It stays on the branch {1}, on this computer only.',
                other: '{0} commits are not on any remote. They stay on the branch {1}, on this computer only.',
              },
              removal.branch
            )
          : null,
      ].filter((line) => line !== null);
      if (!(await confirmDialog('This task has work that is not saved elsewhere', risks, 'Archive anyway'))) return false;
      removal = await attempted(invoke<Removal>('chat_task_archive', { taskId: task.id, confirmed: true }), CODE_FAILURES.archiveTask);
    }
    if (removal.kind === 'removed' && removal.kept) toast(keptMessage(removal.kept, removal.snapshot));
    else toast(removal.kind === 'removed' && removal.snapshot ? `Task archived. Its uncommitted changes are kept in ${removal.snapshot}.` : 'Task archived. Its branch stays in the repository.');
    return true;
  } catch {
    // Already shown.
    return false;
  }
}

/** Refresh the section's actions and list together, including after adding the first repository. */
export function codeTasks(startTask: (anchor: HTMLElement) => void): { el: HTMLElement; refresh: () => Promise<void> } {
  const el = h('section', { class: 'code-tasks' });
  const refresh = async () => {
    const [repos, tasks, statuses, settings] = await Promise.all([call<Repo[]>('chat_repo_list'), call<CodeTask[]>('chat_task_list', {}), call<CodeTaskStatus[]>('chat_task_states'), api.appSettings().catch(() => null)]).catch(
      () => [null, null, null, null] as const
    );
    if (!repos || !tasks || !statuses) return;
    // The sidebar lists the same tasks.
    setCodeTasks(repos, tasks, statuses);
    // A new task's chat belongs in the conversation list too.
    state.conversations = await api.conversations().catch(() => state.conversations);
    changed();
    const known = new Set(repos.map((r) => r.path));
    const approved = (settings?.code_folders ?? []).filter((dir) => !known.has(dir));
    const add = button({ variant: repos.length ? 'secondary' : 'primary', icon: 'folder', label: 'Add a repository', onClick: () => void pickRepository(refresh) });
    const task = button({ variant: 'primary', icon: 'plus', label: 'New task', title: 'A task works on a branch of its own, in its own folder', onClick: () => startTask(task) });
    const scope = listScope();
    clear(
      el,
      h('h2', { class: 'code-tasks-title' }, 'Repositories and tasks'),
      h('div', { class: 'code-home-actions' }, add, repos.length ? task : null),
      repos.length || scope ? projectFilter() : null,
      grouped(repos, 'repoIds', scope).map(([p, items]) =>
        h(
          'section',
          {},
          h('h3', {}, projectLabel(p)),
          items.map((repo) =>
            repoSection(
              repo,
              tasks.filter((t) => t.repoId === repo.id),
              refresh
            )
          )
        )
      ),
      h(
        'div',
        { class: 'code-tasks-add' },
        // Folders already approved for Code, one click each; the picker is the home's "Add a repository".
        approved.map((dir) => button({ size: 'sm', icon: 'plus', label: `Add ${lastName(dir)}`, title: dir, onClick: () => void addRepository(dir, refresh) }))
      )
    );
    el.dispatchEvent(new Event('list-ready', { bubbles: true }));
  };
  void refresh();
  return { el, refresh };
}

/** Keep the dialog visible while git and the dependency setup prepare the worktree. */
export async function newTask(repo: Repo, refresh: () => Promise<void>, initial = '') {
  const agents = await availableAgents();
  let busy = false;
  await modal(
    (close) => {
      const input = h('input', { class: 'input', value: initial, placeholder: 'Describe the task' });
      const map = repositoryMap(repo.id);
      const runBy = agents.length ? runBySelect(agents, defaultAgent(repo.id, agents)) : null;
      const cancel = h('button', { class: 'btn btn-secondary', on: { click: close } }, 'Cancel');
      const create = h('button', { class: 'btn btn-primary' }, 'Create and start');
      const submit = async () => {
        if (busy) return;
        const title = input.value.trim();
        if (!title) return void input.focus();
        const context = map.context();
        map.panel.inert = true;
        busy = input.disabled = cancel.disabled = create.disabled = true;
        if (runBy) runBy.disabled = true;
        create.setAttribute('aria-busy', 'true');
        clear(create, activity('task'), 'Preparing task…');
        try {
          const task = await attempted(invoke<CodeTask>('chat_task_create', { repoId: repo.id, title, agent: runBy?.value || null }), CODE_FAILURES.createTask);
          close();
          toast(`Task created on the branch ${task.branch}.`);
          // Writing what is wanted is asking for it. Its chat opens before the lists refresh,
          // which can take seconds.
          void startTask(task, context ? `${title}\n\n${context}` : title, true, !initial && !context);
          await refresh();
        } catch {
          // The command already showed the error.
          close();
        }
      };
      create.addEventListener('click', submit);
      input.addEventListener('keydown', (e) => {
        if (e.key !== 'Enter') return;
        // Else the same key press reaches the button that opened the dialog, focused again on closing.
        e.preventDefault();
        void submit();
      });
      queueMicrotask(() => input.focus());
      return h('div', { class: 'dialog-small task-new-dialog' }, h('h2', {}, 'New task'), input, map.panel, runBy ? runByField(runBy) : null, h('div', { class: 'dialog-actions' }, cancel, create));
    },
    false,
    () => !busy
  );
}

/** Whether a new task already sent the person to Settings for the model that is missing. */
let askedForModel = false;

/**
 * Opens a task's chat and sends what it is for, so it starts. Should the message not go (no
 * model, say), it stays written in that chat and the task reads Not started. With no model,
 * sending opens Settings: tasks `created` after the first only say that one is missing.
 */
export async function startTask(task: CodeTask, text = drafts()[task.conversations[0] ?? ''] || task.title, created = false, own = false) {
  const chat = task.conversations[0];
  if (!chat) return;
  const missing = noModel();
  const wait = created && missing && askedForModel;
  askedForModel ||= missing;
  saveDraft(chat, wait ? text : '', !own);
  openCreatedTask(task);
  const box = () => document.querySelector<HTMLTextAreaElement>('textarea.composer-input');
  const fill = (value: string) => {
    const input = box();
    if (!input) return;
    input.value = value;
    input.dispatchEvent(new Event('input', { bubbles: true }));
  };
  if (wait) return;
  if (box()?.value === text) fill('');
  const { send } = await import('./send');
  if (await send(text, chat, [], undefined, undefined, [], own)) return;
  saveDraft(chat, text, !own);
  if (!box()?.value) fill(text);
}

function repoSection(repo: Repo, tasks: CodeTask[], refresh: () => Promise<void>): HTMLElement {
  const label = repoLabel(repo, state.projects, state.repos);
  const board = iconButton({ size: 'sm', icon: 'columns', title: 'Board', onClick: () => navigate({ kind: 'board', repoId: repo.id }) });
  board.dataset.returnRow = repo.id;
  const dependencies = h('input', { type: 'checkbox', checked: !repo.skipDependencies });
  dependencies.addEventListener('change', async () => {
    dependencies.disabled = true;
    await call('chat_repo_dependencies', { repoId: repo.id, enabled: dependencies.checked }).catch(shown);
    await refresh();
  });
  const working = tasks.filter((t) => t.state === 'active');
  const remove = async () => {
    if (working.length) {
      toast(
        plural(working.length, {
          one: 'This repository has one active task. Archive it first.',
          other: 'This repository has {0} active tasks. Archive them first.',
        }),
        'error'
      );
      return;
    }
    const ok = await confirmDialog(`Remove ${label.name} from Cortex?`, 'Its folder, branches and commits stay as they are; only the list of its tasks is forgotten.', 'Remove');
    if (!ok) return;
    await call('chat_repo_remove', { repoId: repo.id }).catch(shown);
    await refresh();
  };
  const list = h('div', { class: 'code-task-list' });
  const start = () => void newTask(repo, refresh);
  const draw = (rows: CodeTask[]) => {
    const expanded = new Set([...list.querySelectorAll<HTMLDetailsElement>('details[open]')].map((el) => el.dataset.key));
    const groups = homeGroups(rows, state.taskStatus);
    const confidential = confidentialTasks(rows, state.conversations);
    clear(
      list,
      groups.map(({ key, tasks }) => {
        const heading = h('span', { class: 'code-group-heading' }, GROUP_LABEL[key], h('span', { class: 'code-count', title: GROUP_LABEL[key] }, String(tasks.length)));
        const items = tasks.map((task) => taskRow(task, refresh, expanded.has(task.id), confidential.has(task.id)));
        return key === 'done' ? h('details', { class: 'code-group', 'data-key': 'done', open: expanded.has('done') }, h('summary', {}, heading), items) : h('section', { class: 'code-group' }, h('h3', {}, heading), items);
      }),
      rows.length ? null : h('div', { class: 'code-task-empty' }, button({ size: 'sm', icon: 'plus', label: 'New task', onClick: start }))
    );
  };
  draw(tasks);
  list.addEventListener('code-activity', () => draw(state.codeTasks.filter((t) => t.repoId === repo.id)));
  return h(
    'section',
    { class: 'code-repo' },
    h(
      'div',
      { class: 'code-repo-head' },
      projectIcon(label.icon, 16),
      h('strong', { class: 'no-translate', title: repo.path }, label.name),
      repo.defaultBranch ? h('span', { class: 'code-branch no-translate', title: repo.defaultBranch }, icon('branch', 13), h('span', {}, repo.defaultBranch)) : null,
      h('span', { class: 'grow' }),
      board,
      tasks.length ? iconButton({ size: 'sm', icon: 'plus', title: 'New task', onClick: start }) : null,
      moreActions([
        button({ icon: 'terminal', label: 'Default agent for this repository', onClick: () => void editRepositoryAgent(repo.id) }),
        h('label', { class: 'menu-item static' }, dependencies, 'Copy local dependencies to new task folders'),
        button({ icon: 'trash', label: 'Remove this repository from the list', onClick: () => void remove() }),
      ])
    ),
    list
  );
}

function moreActions(items: HTMLElement[]) {
  const anchor = iconButton({ icon: 'more', title: 'More actions', size: 'sm' });
  const menu = h('div', { class: 'menu' }, items);
  for (const item of items) if (item instanceof HTMLButtonElement) item.className = 'menu-item';
  let close: () => void;
  anchor.addEventListener('click', () => {
    if (anchor.getAttribute('aria-expanded') === 'true') return close();
    close = popover(anchor, menu, 'below', { focus: true });
  });
  menu.addEventListener('click', (e) => {
    if ((e.target as Element).closest('button')) close();
  });
  menu.addEventListener('change', () => close());
  return anchor;
}

const GROUP_LABEL = { needsYou: 'Needs you', running: 'Running', toReview: 'To review', done: 'Done' };
const ROW_ICON = { needsYou: 'bell', running: 'play', toReview: 'eye', done: 'check', failed: 'close', merged: 'branch', archived: 'archive', queued: 'clock' };
const ROW_LABEL = { ...GROUP_LABEL, failed: WORK_LABEL.interrupted, merged: 'Merged', archived: 'Archived task', queued: 'Queued' };

function relativeTime(at: number) {
  const minutes = Math.max(0, Math.floor((Date.now() - at) / 60000));
  const format = new Intl.RelativeTimeFormat(localeOf(), { style: 'short', numeric: 'auto' });
  if (!minutes) return format.format(0, 'second');
  if (minutes < 60) return format.format(-minutes, 'minute');
  if (minutes < 1440) return format.format(-Math.floor(minutes / 60), 'hour');
  return format.format(-Math.floor(minutes / 1440), 'day');
}

function taskRow(task: CodeTask, refresh: () => Promise<void>, expanded: boolean, confidential: boolean): HTMLElement {
  const activity = activityOf(task, state.taskStatus);
  const chat = taskConversation(task, activity);
  const title = confidential ? 'A confidential chat' : task.title;
  const status = homeState(activity, task);
  const detail = badge(activity, task);
  const at = lastActivity(task, state.taskSeen);
  return h(
    'div',
    { class: `code-task ${task.state}`, 'data-task-id': task.id, 'data-return-row': task.id, tabindex: -1 },
    h(
      'details',
      { class: 'code-task-info', 'data-key': task.id, open: expanded },
      h(
        'summary',
        { class: 'code-task-open', title: confidential ? title : `${task.branch} · ${task.worktree}` },
        h(
          'span',
          {
            class: `code-state ${status}`,
            role: 'img',
            'aria-label': notStarted(activity, task) ? detail.label : ROW_LABEL[status],
            title: activity.kind === 'needsYou' && activity.reason === 'limit' ? detail.title : notStarted(activity, task) ? detail.label : ROW_LABEL[status],
          },
          icon(notStarted(activity, task) ? ROW_ICON.queued : ROW_ICON[status], 16)
        ),
        h('span', { class: `code-task-name${confidential ? '' : ' no-translate'}`, dir: 'auto', title }, title),
        at ? h('time', { class: 'muted', title: dateTime(at) }, relativeTime(at)) : null
      ),
      h(
        'div',
        { class: 'code-task-detail' },
        h('span', {}, detail.label),
        h('span', {}, detail.title),
        confidential ? null : h('code', { class: 'no-translate', title: task.branch }, task.branch),
        task.merged ? h('span', { class: 'no-translate' }, mergeDetail(task.merged)) : null,
        agentLine(task)
      )
    ),
    taskButtons(task, title, refresh)
  );
}

/** The one thing to do next with a task, and the rest under "…": the same in the lists and on the board. */
export function taskButtons(task: CodeTask, title: string, refresh: () => Promise<void>): HTMLElement[] {
  const activity = activityOf(task, state.taskStatus);
  const chat = taskConversation(task, activity);
  const rest = taskActions(task, refresh);
  const open = (icon?: string) => button({ size: 'sm', variant: 'subtle', icon, label: 'Open', disabled: !chat, onClick: () => chat && navigate({ kind: 'chat', id: chat }) });
  if (task.state !== 'active') return [open(), moreActions(rest)];
  const review = (label: string, icon?: string) => button({ size: 'sm', icon, label, onClick: async () => chat && (await import('./changes')).openChanges(chat, title, () => void refresh()) });
  let next: HTMLButtonElement | null = null;
  if (notStarted(activity, task)) next = button({ size: 'sm', icon: 'play', label: 'Start', onClick: () => void startTask(task) });
  else if (task.merged) next = rest.shift()!;
  else if (chat && homeState(activity, task) === 'toReview') next = review('Review');
  else if (chat) rest.unshift(review('Changes', 'file'));
  if (next) rest.unshift(open('chat'));
  return [next ?? open(), moreActions(rest)];
}

/** A task's actions for its state: Restore and Forget (orphan), Restore (archived), Clean up (merged), Archive. */
function taskActions(task: CodeTask, refresh: () => Promise<void>): HTMLButtonElement[] {
  const restore = button({
    size: 'sm',
    variant: 'subtle',
    icon: 'undo',
    label: 'Restore',
    onClick: async () => {
      try {
        const restored = await attempted(invoke<CodeTask>('chat_task_restore', { taskId: task.id }), CODE_FAILURES.restoreTask);
        // They were made on other commits than those of the task's branch.
        toast(restored.snapshot ? `Task folder restored, without its uncommitted changes. They are still in ${restored.snapshot}.` : 'Task folder restored.');
        await refresh();
      } catch {
        // Already shown.
      }
    },
  });
  const archive = button({
    size: 'sm',
    variant: 'subtle',
    icon: 'archive',
    label: 'Archive',
    onClick: async () => {
      if (await archiveTask(task)) await refresh();
    },
  });
  const cleanUp = button({
    size: 'sm',
    variant: 'primary',
    icon: 'archive',
    label: 'Clean up',
    title: 'Remove the task folder and branch once all changes are merged',
    onClick: async () => {
      if (await cleanupTask(task)) await refresh();
    },
  });
  const forget = button({
    size: 'sm',
    variant: 'subtle',
    icon: 'trash',
    label: 'Remove from list',
    onClick: async () => {
      const body = `The task folder is missing. Removing the task from the list keeps branch ${task.branch} and its chats.`;
      const ok = await confirmDialog('Remove this task from the list?', [body], 'Remove from list');
      if (!ok) return;
      await attempted(invoke('chat_task_forget', { taskId: task.id }), CODE_FAILURES.removeTask).catch(shown);
      await refresh();
    },
  });
  return task.state === 'orphan' ? [restore, forget] : task.state === 'archived' ? [restore] : task.merged ? [cleanUp, archive] : [archive];
}

/** Adds the repository at `dir`, a folder approved or just picked; the backend checks which. */
async function addRepository(dir: string, refresh: (repo: Repo) => Promise<void>) {
  try {
    const repo = await call<Repo>('chat_repo_add', { path: dir });
    const label = repoLabel(repo, state.projects, state.repos);
    toast(`Added ${label.name}.`);
    await refresh(repo);
  } catch {
    // Already shown.
  }
}

/** The folder picker, the question the Code home asks before a folder's first use, then adding. */
export async function pickRepository(refresh: (repo: Repo) => Promise<void>) {
  const picked = await reported(api.pickDirectory()).catch(shown);
  if (!picked) return;
  const dir = repositoryOf(picked.path) ?? picked.path;
  const settings = await api.appSettings().catch(() => null);
  if (!settings?.code_folders.includes(dir) && !(await askForCode({ ...picked, path: dir }))) return;
  await addRepository(dir, refresh);
}
