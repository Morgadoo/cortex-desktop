/**
 * A code task's status as the page shows it: the statuses the backend works out
 * (`chat_task_states`, then `chat://code-task` as they change) kept in the state with the
 * repositories and tasks, and the badge that shows one in the shared vocabulary of
 * `core/work-state.ts` (Na fila with its place, A trabalhar, Precisa de ti, Para rever,
 * Concluída, Interrompida; R3.8's PR aberto and CI a correr / a falhar / passou for an open
 * pull request, Arquivada in the archived list), and the grouping of tasks by repository the
 * sidebar draws. Shared by the sidebar, the board and the Code home; no window is needed but for
 * the badge.
 */
import { api } from '../core/api';
import { call, shown } from '../core/call';
import type { CiState, CodeTask, CodeTaskStatus, ConversationSummary, Repo, TaskActivity, TaskSettings, Unverified, Waiting } from '../core/generated/ipc';
import { changed, state } from '../core/state';
import { h } from '../ui/h';
import { blocks, codeTaskState, limitText, queueLine, UNVERIFIED, WORK_LABEL, WORK_MEANING, type WorkState } from '../core/work-state';
import { activity } from '../ui/activity';
import { shortDate } from '../core/locale';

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
  if (task.merged) return { kind: 'merged' };
  if (task.closed) return { kind: 'closed' };
  if (task.state === 'orphan') return { kind: 'orphan' };
  if (task.lastRun?.end === 'failed') return { kind: 'needsYou', reason: 'failed' };
  if (task.lastRun?.limit) return { kind: 'needsYou', reason: 'limit' };
  if (task.lastRun?.unverified && blocks(task.lastRun.unverified)) return { kind: 'needsYou', reason: 'unverified' };
  if (task.pr && (task.pr.state === 'open' || task.pr.state === 'draft')) return { kind: 'prOpen', ci: task.pr.ci };
  return task.lastRun?.end === 'changes' ? { kind: 'toReview' } : { kind: 'idle' };
}

export type BadgeTone = 'queued' | 'running' | 'needs' | 'review' | 'idle' | 'pr' | 'merged';

/** An open pull request's badge, by its CI. */
function prBadge(ci: CiState): { label: string; title: string; tone: BadgeTone } {
  switch (ci) {
    case 'running':
      return { label: 'CI running', title: 'To review: its pull request is open and its checks are running.', tone: 'queued' };
    case 'failing':
      return { label: 'CI failing', title: 'To review: a check of its pull request failed. "Fix CI" sends the failure to the agent.', tone: 'needs' };
    case 'passing':
      return { label: 'CI passed', title: 'To review: its pull request is open and every check passed.', tone: 'review' };
    case 'none':
      return { label: 'PR open', title: 'To review: its pull request is open.', tone: 'pr' };
  }
}

const NO_MODEL = 'Not started yet: a model is missing. Choose one, then press Start.';
/** As sending would find it: an outside agent in the list is not a model Cortex answers with. */
export const noModel = () => state.modelsLoaded && !state.model && !state.defaultModel;

/** Each state's colour. */
const TONE: Record<WorkState, BadgeTone> = { queued: 'queued', working: 'running', needsYou: 'needs', toReview: 'review', done: 'merged', interrupted: 'needs' };

/**
 * How a status reads on its badge: a short label from the shared vocabulary, a sentence for the
 * tooltip, and its colour. `task` tells a task that never ran (Not started) from one that finished
 * (Completed); `limit` is the number of tasks that run at once, for the queue's sentence.
 */
export function badge(activity: TaskActivity, task: Pick<CodeTask, 'lastRun'> = { lastRun: null }, limit = state.taskLimit): { label: string; title: string; tone: BadgeTone } {
  const work = codeTaskState(activity, task);
  const plain = (title: string = WORK_MEANING[work]) => ({ label: WORK_LABEL[work], title, tone: TONE[work] });
  switch (activity.kind) {
    case 'queued':
      return { label: `Queued · ${activity.position}`, title: queueLine(activity.position, limit), tone: 'queued' };
    case 'idle':
      return task.lastRun ? plain(task.lastRun.end === 'failed' ? WORK_MEANING.interrupted : 'Its last run finished with nothing to review.') : { label: 'Not started', title: noModel() ? NO_MODEL : queueLine(null, limit), tone: 'queued' };
    case 'needsYou':
      if (activity.reason === 'unverified') return plain(task.lastRun?.unverified ? UNVERIFIED[task.lastRun.unverified] : 'Needs you');
      if (activity.reason === 'limit') return plain(limitText(task.lastRun?.limit));
      return plain(activity.reason === 'approval' ? 'Waiting for you to approve a step.' : activity.reason === 'question' ? 'Waiting for your answer.' : 'Its last run failed. Open it to see why; a new message goes on.');
    case 'toReview':
      // Edits with no test run, or a doubt about it, are still work to review, with a note.
      return task.lastRun?.unverified && !blocks(task.lastRun.unverified) ? plain(UNVERIFIED[task.lastRun.unverified]) : plain();
    case 'archived':
      return { label: 'Archived task', title: 'Its branch stays in the repository; restore it from the Code home.', tone: 'idle' };
    case 'prOpen':
      return prBadge(activity.ci);
    case 'merged':
      return { label: 'Merged', title: 'The branch is merged. Clean up to remove the task folder and branch.', tone: 'merged' };
    case 'closed':
      return { label: 'Closed task', title: 'Closed without merging', tone: 'idle' };
    case 'orphan':
      return plain('The task folder is missing. Restore it from the branch or remove the task from the list.');
    default:
      return plain();
  }
}

/** The recorded integration date and the task commit, shared by list and board. */
export function mergeDetail(merge: NonNullable<CodeTask['merged']>): string {
  return `${shortDate(merge.at)} · ${merge.commit.slice(0, 7)}`;
}

/** The badge element for a task. */
export function taskBadge(task: CodeTask, showDetail = false): HTMLElement {
  const b = badge(activityOf(task, state.taskStatus), task);
  const detail = b.tone === 'merged' && task.merged ? mergeDetail(task.merged) : '';
  // A task at work says so with the same dot pulse as a chat at work in the sidebar.
  return h(
    'span',
    { class: `task-badge app-text ${b.tone}`, title: detail || b.title, 'data-task-id': task.id },
    b.tone === 'running' ? activity('task', 12) : null,
    b.label,
    showDetail && detail ? h('span', { class: 'no-translate' }, ` · ${detail}`) : null
  );
}

/** Loads the repositories, tasks and statuses into the state; the sidebar redraws. */
export async function loadCodeTasks(): Promise<void> {
  const [repos, tasks, statuses, settings] = await Promise.all([
    call<Repo[]>('chat_repo_list'),
    call<CodeTask[]>('chat_task_list', {}),
    call<CodeTaskStatus[]>('chat_task_states'),
    call<TaskSettings>('chat_task_settings').catch(() => null),
  ]).catch(() => [null, null, null, null] as const);
  if (!repos || !tasks || !statuses) return;
  if (settings) state.taskLimit = settings.maxRunning;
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
  if (!task || task.closed) return true;
  switch (status.activity.kind) {
    case 'prOpen':
    case 'merged':
    case 'closed':
    case 'orphan':
    case 'archived':
      return true;
    default:
      return false;
  }
}

/**
 * Whether a status just started waiting for the person (an approval or an answer), so the page
 * tells them when the task is not on screen: a background task that waits is otherwise only a
 * badge in the sidebar.
 */
export function startsWaiting(before: TaskActivity | undefined, after: TaskActivity): boolean {
  if (after.kind !== 'needsYou' || after.reason === 'failed') return false;
  return !(before?.kind === 'needsYou' && before.reason === after.reason);
}

/** What the notice says when task `title` starts waiting for `reason`. */
export function waitingNotice(title: string, reason: Waiting, missing?: Unverified): string {
  if (reason === 'unverified') return missing ? UNVERIFIED[missing] : 'Needs you';
  if (reason === 'limit') return `“${title}” reached a limit.`;
  return reason === 'question' ? `“${title}” needs you: it is waiting for your answer.` : `“${title}” needs you: it is waiting for your approval.`;
}

/** Code home must also move the task and update both group counts. */
export function refreshBadges(taskId: string) {
  document.querySelector(`.code-task[data-task-id="${CSS.escape(taskId)}"]`)?.dispatchEvent(new Event('code-activity', { bubbles: true }));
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
  if (task && !task.lastRun && (!activity || activity.kind === 'idle') && noModel()) {
    const choose = () => void import('../settings/index').then((s) => s.openSettings('model', 'providers-and-api-keys'));
    return h('div', { class: 'task-queued', role: 'status' }, h('span', { class: 'grow' }, NO_MODEL), h('button', { class: 'link-btn', on: { click: choose } }, 'Choose a model'));
  }
  if (activity?.kind !== 'queued') return null;
  return h(
    'div',
    { class: 'task-queued', role: 'status' },
    h('span', { class: 'grow' }, queueLine(activity.position, state.taskLimit)),
    h('button', { class: 'link-btn', on: { click: () => void api.cancel(conversationId).catch(shown) } }, 'Cancel')
  );
}

/** Git log --oneline abbreviates the hash itself. Only a task has a Branch tab. */
export function commitReceipt(line: string, task: Pick<CodeTask, 'pr'> | null) {
  return { summary: line.replace(/^([0-9a-f]+) /, '$1: '), suggestBranch: task !== null && !task.pr };
}
