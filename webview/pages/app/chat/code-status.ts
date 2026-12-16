/**
 * A code task's status as the page shows it: the statuses the backend works out
 * (`chat_task_states`, then `chat://code-task` as they change) kept in the state with the
 * repositories and tasks, and the badge that shows one (A trabalhar, Precisa de ti, Para rever,
 * Inativa, Arquivada, or queued with its place), and the grouping of tasks by repository the
 * sidebar draws. Shared by the sidebar and the Code home; no window is needed but for the badge.
 */
import { api } from '../core/api';
import { call, shown } from '../core/call';
import type { CodeTask, CodeTaskStatus, ConversationSummary, Repo, TaskActivity } from '../core/generated/ipc';
import { changed, state } from '../core/state';
import { h } from '../ui/h';

/** What the grouping reads of a conversation. */
type CodeChat = Pick<ConversationSummary, 'id' | 'archived' | 'projectId' | 'agentId' | 'workdir' | 'codeTaskId'>;

export interface RepoGroup {
  repo: Repo;
  /** Its active tasks, newest first. */
  active: CodeTask[];
  archived: CodeTask[];
}

/**
 * One group per repository, in the order they were added, and the Code chats listed under no
 * repository: those with a working folder (not archived, in no project, of no agent) whose task
 * is not one of the repositories' tasks.
 */
export function groupCodeList<C extends CodeChat>(repos: readonly Repo[], tasks: readonly CodeTask[], conversations: readonly C[]): { groups: RepoGroup[]; loose: C[] } {
  const listed = new Set(repos.map((r) => r.id));
  const known = new Set(tasks.filter((t) => listed.has(t.repoId)).map((t) => t.id));
  const newest = (a: CodeTask, b: CodeTask) => b.createdAt.localeCompare(a.createdAt);
  const groups = repos.map((repo) => {
    const mine = tasks.filter((t) => t.repoId === repo.id);
    return { repo, active: mine.filter((t) => t.state === 'active').sort(newest), archived: mine.filter((t) => t.state === 'archived').sort(newest) };
  });
  const loose = conversations.filter((c) => !c.archived && !c.projectId && !c.agentId && Boolean(c.workdir) && !(c.codeTaskId && known.has(c.codeTaskId)));
  return { groups, loose };
}

/**
 * A task's status: what the backend last said, else what the task itself records (before the
 * statuses have loaded), as `task_runs.rs → resting` works it out.
 */
export function activityOf(task: CodeTask, statuses: ReadonlyMap<string, TaskActivity>): TaskActivity {
  const told = statuses.get(task.id);
  if (told) return told;
  if (task.state === 'archived') return { kind: 'archived' };
  switch (task.lastRun?.end) {
    case 'changes':
      return { kind: 'toReview' };
    case 'failed':
      return { kind: 'needsYou', reason: 'failed' };
    default:
      return { kind: 'idle' };
  }
}

export type BadgeTone = 'queued' | 'running' | 'needs' | 'review' | 'idle';

/** How a status reads on its badge: a short label, a sentence for the tooltip, and its colour. */
export function badge(activity: TaskActivity): { label: string; title: string; tone: BadgeTone } {
  switch (activity.kind) {
    case 'queued':
      return { label: `Queued · ${activity.position}`, title: `Number ${activity.position} in the queue. It starts when a running task finishes.`, tone: 'queued' };
    case 'running':
      return { label: 'Working', title: 'The assistant is working on this task.', tone: 'running' };
    case 'needsYou':
      return {
        label: 'Needs you',
        title: activity.reason === 'approval' ? 'Waiting for you to approve a step.' : activity.reason === 'question' ? 'Waiting for your answer.' : 'The last run failed.',
        tone: 'needs',
      };
    case 'toReview':
      return { label: 'To review', title: 'The last run finished with changes to review.', tone: 'review' };
    case 'idle':
      return { label: 'Inactive', title: 'Nothing is running in this task.', tone: 'idle' };
    case 'archived':
      return { label: 'Archived task', title: 'Its branch stays in the repository; restore it from the Code home.', tone: 'idle' };
  }
}

/** The badge element for a task. */
export function taskBadge(task: CodeTask): HTMLElement {
  const b = badge(activityOf(task, state.taskStatus));
  return h('span', { class: `task-badge app-text ${b.tone}`, title: b.title, 'data-task-id': task.id }, b.label);
}

/** Loads the repositories, tasks and statuses into the state; the sidebar redraws. */
export async function loadCodeTasks(): Promise<void> {
  const [repos, tasks, statuses] = await Promise.all([call<Repo[]>('chat_repo_list'), call<CodeTask[]>('chat_task_list', {}), call<CodeTaskStatus[]>('chat_task_states')]).catch(() => [null, null, null] as const);
  if (!repos || !tasks || !statuses) return;
  setCodeTasks(repos, tasks, statuses);
}

/** Puts what was loaded into the state. */
export function setCodeTasks(repos: Repo[], tasks: CodeTask[], statuses?: CodeTaskStatus[]) {
  state.repos = repos;
  state.codeTasks = tasks;
  if (statuses) state.taskStatus = new Map(statuses.map((s) => [s.taskId, s.activity]));
  changed();
}

/** A status the backend sent; true when the task is not known yet, so the caller reloads. */
export function applyTaskStatus(status: CodeTaskStatus): boolean {
  state.taskStatus.set(status.taskId, status.activity);
  changed();
  return !state.codeTasks.some((t) => t.id === status.taskId);
}

/** Lists drawn once (the Code home's) keep their rows: their badges for `taskId` change in place. */
export function refreshBadges(taskId: string) {
  const task = state.codeTasks.find((t) => t.id === taskId);
  if (!task) return;
  for (const old of document.querySelectorAll<HTMLElement>(`.task-badge[data-task-id="${CSS.escape(taskId)}"]`)) old.replaceWith(taskBadge(task));
}

/**
 * While the chat's task waits in the queue, a line that says so and where, with a way out: the
 * message starts by itself when a running task finishes.
 */
export function queueNotice(conversationId: string): HTMLElement | null {
  const task = state.codeTasks.find((t) => t.conversations.includes(conversationId));
  const activity = task ? state.taskStatus.get(task.id) : undefined;
  if (activity?.kind !== 'queued') return null;
  return h(
    'div',
    { class: 'task-queued', role: 'status' },
    h('span', { class: 'grow' }, `Waiting for a free slot: number ${activity.position} in the queue. It starts when a running task finishes.`),
    h('button', { class: 'link-btn', on: { click: () => void api.cancel(conversationId).catch(shown) } }, 'Cancel')
  );
}
