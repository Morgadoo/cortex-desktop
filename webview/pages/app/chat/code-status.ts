/**
 * A code task's status as the page shows it: the statuses the backend works out
 * (`chat_task_states`, then `chat://code-task` as they change) kept in the state with the
 * repositories and tasks, and the badge that shows one (A trabalhar, Precisa de ti, Para rever,
 * Inativa, Arquivada, queued with its place, and R3.8's PR aberto, CI a correr / a falhar /
 * passou, Integrada and Órfã), and the grouping of tasks by repository the
 * sidebar draws. Shared by the sidebar and the Code home; no window is needed but for the badge.
 */
import { api } from '../core/api';
import { call, shown } from '../core/call';
import type { CiState, CodeTask, CodeTaskStatus, ConversationSummary, Repo, TaskActivity } from '../core/generated/ipc';
import { changed, state } from '../core/state';
import { h } from '../ui/h';

/** What the grouping reads of a conversation. */
type CodeChat = Pick<ConversationSummary, 'id' | 'archived' | 'projectId' | 'agentId' | 'workdir' | 'codeTaskId'>;

export interface RepoGroup {
  repo: Repo;
  /** Its tasks that are not archived (orphans included: they need the user), newest first. */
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
    return { repo, active: mine.filter((t) => t.state !== 'archived').sort(newest), archived: mine.filter((t) => t.state === 'archived').sort(newest) };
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
  if (task.state === 'orphan') return { kind: 'orphan' };
  if (task.merged) return { kind: 'merged' };
  if (task.lastRun?.end === 'failed') return { kind: 'needsYou', reason: 'failed' };
  if (task.pr && (task.pr.state === 'open' || task.pr.state === 'draft')) return { kind: 'prOpen', ci: task.pr.ci };
  return task.lastRun?.end === 'changes' ? { kind: 'toReview' } : { kind: 'idle' };
}

export type BadgeTone = 'queued' | 'running' | 'needs' | 'review' | 'idle' | 'pr' | 'merged';

/** An open pull request's badge, by its CI. */
function prBadge(ci: CiState): { label: string; title: string; tone: BadgeTone } {
  switch (ci) {
    case 'running':
      return { label: 'CI running', title: 'Its pull request is open and its checks are running.', tone: 'queued' };
    case 'failing':
      return { label: 'CI failing', title: 'A check of its pull request failed. "Fix CI" sends the failure to the agent.', tone: 'needs' };
    case 'passing':
      return { label: 'CI passed', title: 'Its pull request is open and every check passed.', tone: 'review' };
    case 'none':
      return { label: 'PR open', title: 'Its pull request is open.', tone: 'pr' };
  }
}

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
    case 'prOpen':
      return prBadge(activity.ci);
    case 'merged':
      return { label: 'Merged', title: 'Its branch is merged. Clean it up to remove its worktree and branch.', tone: 'merged' };
    case 'orphan':
      return { label: 'Orphaned', title: 'Its worktree is gone. Restore it from its branch, or forget the task.', tone: 'needs' };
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

/**
 * A status the backend sent; true when the caller should reload the tasks: the task is not known
 * yet, or the status is about its pull request, merge or worktree, which its record holds. The
 * last run it carries (with its change count) replaces the task's; none means unchanged (a
 * queue position), never erased.
 */
export function applyTaskStatus(status: CodeTaskStatus, now: number = Date.now()): boolean {
  state.taskStatus.set(status.taskId, status.activity);
  state.taskSeen.set(status.taskId, now);
  const task = state.codeTasks.find((t) => t.id === status.taskId);
  if (task && status.lastRun) task.lastRun = status.lastRun;
  changed();
  if (!task) return true;
  switch (status.activity.kind) {
    case 'prOpen':
    case 'merged':
    case 'orphan':
    case 'archived':
      return true;
    default:
      return false;
  }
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
