/**
 * The Código pillar's repositories and their code tasks, listed on the Code home: add a
 * repository, start a task, open, archive or restore it, each task with its status badge. The
 * sidebar groups the same tasks by repository (`shell/code-list.ts`). Every change is one backend command: the page names a repository and a title, never a
 * folder for a chat, a branch or a permission. A task can be run by an external agent (R3.10): New
 * task offers the choice when one is available, and the task's row shows what the agent reported
 * it spent, or that the cost is unknown.
 */
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { button, field, iconButton } from '../ui/ui';
import { confirmDialog, modal, promptText, toast } from '../ui/overlay';
import { api } from '../core/api';
import { call, reported, shown } from '../core/call';
import { plural } from '../core/plural';
import { changed, navigate, state } from '../core/state';
import type { AgentUsage, CodeTask, Cost, ModelView, Removal, Repo, CodeTaskStatus } from '../core/generated/ipc';
import { setCodeTasks, taskBadge } from './code-status';
import { cleanupTask } from './task-pr';
import { repositoryOf } from './workdir';

/** The folder's last name, as a list shows it. */
const lastName = (path: string) => path.split(/[\\/]/).filter(Boolean).pop() ?? path;

/**
 * Archives a task after asking; work that exists nowhere else gets a second, explicit warning.
 * Resolves to whether the task was archived.
 */
export async function archiveTask(task: CodeTask): Promise<boolean> {
  const ok = await confirmDialog(
    'Archive this task?',
    [`The folder ${lastName(task.worktree)} is deleted and removed from git's list of worktrees.`, `The branch ${task.branch} and its commits stay in the repository; restoring the task brings the folder back.`],
    'Archive'
  );
  if (!ok) return false;
  try {
    let removal = await call<Removal>('chat_task_archive', { taskId: task.id, confirmed: false });
    if (removal.kind === 'atRisk') {
      const risks = [
        removal.uncommitted
          ? plural(removal.uncommitted, {
              one: 'One file has uncommitted changes. They are kept in a snapshot in the repository, but leave the folder.',
              other: '{0} files have uncommitted changes. They are kept in a snapshot in the repository, but leave the folder.',
            })
          : null,
        removal.unpushed
          ? plural(
              removal.unpushed,
              {
                one: 'One commit is not on any remote. It stays on the branch {1}, on this computer only.',
                other: '{0} commits are not on any remote. They stay on the branch {1}, on this computer only.',
              },
              task.branch
            )
          : null,
      ].filter((text): text is string => text !== null);
      if (!(await confirmDialog('This task has work that is not saved elsewhere', risks, 'Archive anyway'))) return false;
      removal = await call<Removal>('chat_task_archive', { taskId: task.id, confirmed: true });
    }
    toast(removal.kind === 'removed' && removal.snapshot ? `Task archived. Its uncommitted changes are kept in ${removal.snapshot}.` : 'Task archived. Its branch stays in the repository.');
    return true;
  } catch {
    // Already shown.
    return false;
  }
}

/**
 * The list, filled in once the repositories and tasks have loaded; `refresh` loads them again and
 * `onLoaded` runs after each load (the Code home's actions follow the repositories).
 */
export function codeTasks(onLoaded: () => void = () => {}): { el: HTMLElement; refresh: () => Promise<void> } {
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
    clear(
      el,
      h('h2', { class: 'code-tasks-title' }, 'Repositories and tasks'),
      repos.length ? null : h('p', { class: 'muted' }, 'Add a repository to start tasks that each work in their own worktree and branch.'),
      repos.map((repo) =>
        repoSection(
          repo,
          tasks.filter((t) => t.repoId === repo.id),
          refresh
        )
      ),
      h(
        'div',
        { class: 'code-tasks-add' },
        // Folders already approved for Code, one click each; the picker is the home's "Add a repository".
        approved.map((dir) => button({ size: 'sm', icon: 'plus', label: `Add ${lastName(dir)}`, title: dir, onClick: () => void addRepository(dir, refresh) }))
      )
    );
    onLoaded();
  };
  void refresh();
  return { el, refresh };
}

/**
 * What the chat says when an external agent's session could not go on (sent by the backend,
 * `turn/external_turn.rs`); listed here so the interface translates them.
 */
export const agentNotices = (name: string) => [`${name} cannot resume sessions, so it started a new one with a summary of this chat.`, `${name} could not resume its earlier session, so it started a new one with a summary of this chat.`];

/**
 * Asks for the task's title and, when an external agent is available, who runs it (Cortex first);
 * resolves to null when cancelled. With no agent it is the plain title prompt.
 */
async function askTask(agents: ModelView[]): Promise<{ title: string; agent: string | null } | null> {
  if (!agents.length) {
    const title = await promptText('New task', '', 'What the task is about');
    return title ? { title, agent: null } : null;
  }
  let result: { title: string; agent: string | null } | null = null;
  await modal((close) => {
    const input = h('input', { class: 'input', placeholder: 'What the task is about' });
    const runBy = h(
      'select',
      { class: 'input', 'aria-label': 'Run by' },
      h('option', { value: '' }, 'Cortex'),
      agents.map((a) => h('option', { value: a.reference, class: 'no-translate' }, a.name))
    );
    const submit = () => {
      const title = input.value.trim();
      if (!title) return void input.focus();
      result = { title, agent: runBy.value || null };
      close();
    };
    input.addEventListener('keydown', (e) => {
      if (e.key !== 'Enter') return;
      // Else the same key press reaches the button that opened the dialog, focused again on closing.
      e.preventDefault();
      submit();
    });
    queueMicrotask(() => input.focus());
    return h(
      'div',
      { class: 'dialog-small task-new-dialog' },
      h('h2', {}, 'New task'),
      input,
      field('Run by', runBy, 'An external agent works in the task with its own tools and permissions.'),
      h('div', { class: 'dialog-actions' }, h('button', { class: 'btn btn-secondary', on: { click: close } }, 'Cancel'), h('button', { class: 'btn btn-primary', on: { click: submit } }, 'Create'))
    );
  });
  return result;
}

/** Asks for a task's title (and who runs it) and creates it in `repo`; one backend command. */
export async function newTask(repo: Repo, refresh: () => Promise<void>) {
  const agents = await call<ModelView[]>('chat_task_agents').catch(() => [] as ModelView[]);
  const asked = await askTask(agents);
  if (!asked) return;
  try {
    const task = await call<CodeTask>('chat_task_create', { repoId: repo.id, title: asked.title, agent: asked.agent });
    toast(`Task created on the branch ${task.branch}.`);
    await refresh();
  } catch {
    // Already shown.
  }
}

/** The interface's language, for numbers; the default where there is no page (tests). */
const numberLocale = () => globalThis.document?.documentElement.lang || undefined;

/** An amount of money as the interface's language writes it in its currency. */
function money(cost: Cost): string {
  try {
    return new Intl.NumberFormat(numberLocale(), { style: 'currency', currency: cost.currency, maximumFractionDigits: cost.amount < 1 ? 4 : 2 }).format(cost.amount);
  } catch {
    return [cost.amount.toFixed(4), cost.currency].join(' ');
  }
}

/** What a task's external agents reported they spent: the cost per currency, the tokens, and the runs that reported nothing. */
export function usageParts(usage: AgentUsage): string[] {
  const parts: string[] = [];
  if (usage.costs.length) parts.push(usage.costs.map(money).join(' + '));
  else parts.push('cost unknown');
  if (usage.tokens !== null) parts.push(`${new Intl.NumberFormat(numberLocale()).format(usage.tokens)} tokens`);
  if (usage.unmeasured && usage.unmeasured < usage.runs) parts.push(plural(usage.unmeasured, { one: 'One run not measured', other: '{0} runs not measured' }));
  return parts;
}

/** The task's external agent and what it reported, under its title; nothing when no agent ran in it. */
function agentLine(task: CodeTask): HTMLElement | null {
  const usage = task.agentUsage;
  if (!usage?.runs) return null;
  const last = [...(task.agentSessions ?? [])].sort((a, b) => b.at.localeCompare(a.at))[0];
  return h(
    'span',
    { class: 'code-task-agent muted', title: 'What the agent reported; nothing is estimated.' },
    last ? h('span', { class: 'no-translate' }, last.name) : null,
    usageParts(usage).map((p) => h('span', {}, p))
  );
}

function repoSection(repo: Repo, tasks: CodeTask[], refresh: () => Promise<void>): HTMLElement {
  // Orphans are listed with the active tasks: they need the user.
  const active = tasks.filter((t) => t.state !== 'archived');
  const working = tasks.filter((t) => t.state === 'active');
  const archived = tasks.filter((t) => t.state === 'archived');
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
    const ok = await confirmDialog(`Remove ${repo.name} from Cortex?`, 'Its folder, branches and commits stay as they are; only the list of its tasks is forgotten.', 'Remove');
    if (!ok) return;
    await call('chat_repo_remove', { repoId: repo.id }).catch(shown);
    await refresh();
  };
  return h(
    'section',
    { class: 'code-repo' },
    h(
      'div',
      { class: 'code-repo-head' },
      icon('folder', 16),
      h('strong', { class: 'no-translate' }, repo.name),
      h('span', { class: 'muted code-repo-path no-translate', title: repo.path }, repo.defaultBranch ? `${repo.path} · ${repo.defaultBranch}` : repo.path),
      h('span', { class: 'grow' }),
      button({ size: 'sm', variant: 'subtle', icon: 'columns', label: 'Board', title: 'The tasks in columns: queued, working, needs you, to review, done', onClick: () => navigate({ kind: 'board', repoId: repo.id }) }),
      button({ size: 'sm', icon: 'plus', label: 'New task', onClick: () => void newTask(repo, refresh) }),
      iconButton({ icon: 'trash', title: 'Remove this repository from the list', size: 'sm', onClick: () => void remove() })
    ),
    active.length
      ? h(
          'div',
          { class: 'code-task-list' },
          active.map((t) => taskRow(t, refresh))
        )
      : h('p', { class: 'muted code-task-empty' }, 'No active tasks.'),
    archived.length
      ? h(
          'details',
          { class: 'code-task-archived' },
          h('summary', {}, plural(archived.length, { one: 'One archived task', other: '{0} archived tasks' })),
          h(
            'div',
            { class: 'code-task-list' },
            archived.map((t) => taskRow(t, refresh))
          )
        )
      : null
  );
}

function taskRow(task: CodeTask, refresh: () => Promise<void>): HTMLElement {
  const chat = task.conversations[0];
  const open = h(
    'button',
    { class: 'code-task-open', title: task.worktree, disabled: !chat },
    icon('branch', 14),
    h('span', { class: 'code-task-name no-translate' }, task.title),
    h('span', { class: 'muted code-task-branch no-translate' }, task.branch),
    agentLine(task),
    taskBadge(task)
  );
  open.addEventListener('click', () => chat && navigate({ kind: 'chat', id: chat }));
  return h('div', { class: `code-task ${task.state}` }, open, taskActions(task, refresh));
}

/** A task's actions for its state: Restore and Forget (orphan), Restore (archived), Clean up (merged), Archive. Shared with the board. */
export function taskActions(task: CodeTask, refresh: () => Promise<void>): HTMLButtonElement[] {
  const restore = button({
    size: 'sm',
    variant: 'subtle',
    icon: 'undo',
    label: 'Restore',
    onClick: async () => {
      try {
        await call<CodeTask>('chat_task_restore', { taskId: task.id });
        toast('Task restored in its worktree.');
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
    title: 'Remove its worktree, and its branch once everything on it is merged',
    onClick: async () => {
      if (await cleanupTask(task)) await refresh();
    },
  });
  const forget = button({
    size: 'sm',
    variant: 'subtle',
    icon: 'trash',
    label: 'Forget',
    onClick: async () => {
      const body = `Its worktree is gone. The task leaves the list; the branch ${task.branch} and its chats stay.`;
      const ok = await confirmDialog('Forget this task?', [body], 'Forget');
      if (!ok) return;
      await call('chat_task_forget', { taskId: task.id }).catch(shown);
      await refresh();
    },
  });
  return task.state === 'orphan' ? [restore, forget] : task.state === 'archived' ? [restore] : task.merged ? [cleanUp, archive] : [archive];
}

/** Adds the repository at `dir`, a folder approved or just picked; the backend checks which. */
async function addRepository(dir: string, refresh: () => Promise<void>) {
  try {
    const repo = await call<Repo>('chat_repo_add', { path: dir });
    toast(`Added ${repo.name}.`);
    await refresh();
  } catch {
    // Already shown.
  }
}

/** The folder picker, the question the Code home asks before a folder's first use, then adding. */
export async function pickRepository(refresh: () => Promise<void>) {
  const picked = await reported(api.pickDirectory()).catch(shown);
  if (!picked) return;
  const dir = repositoryOf(picked) ?? picked;
  const settings = await api.appSettings().catch(() => null);
  if (!settings?.code_folders.includes(dir)) {
    const allowed = await confirmDialog(
      'Use this folder for Code chats?',
      `A Code chat you start in ${dir} will be able to read and change its files and run commands there. Only that chat gets this access, not your other chats.`,
      'Allow',
      false
    );
    if (!allowed) return;
  }
  await addRepository(dir, refresh);
}
