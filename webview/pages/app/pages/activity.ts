/** Shared Activity data and actions for the sidebar, Today and the Activity page. */
import { api } from '../core/api';
import { changed, navigate, state } from '../core/state';
import { approveFromActivity, approveOutsideRuns, showOutsideRuns } from '../core/prefs';
import { readableName } from '../core/model-list';
import { continueStopped } from '../chat/resume-card';
import { activityOf } from '../chat/code-status';
import { MISSING_RESULT, openRecordedReport } from './recorded-navigation';
import { editTask } from './tasks';
import { toast } from '../ui/overlay';
import { listen } from '../../../shared/tauri';
import { h } from '../ui/h';
import { needsYouCount, type ActivityInput, type ActivityRow, type RowKind, type RowNote, type RowPlace, type RowSource } from './activity-model';

/** What the model reads, from the state. */
export function activityInput(): ActivityInput {
  return {
    approvals: state.approvals,
    live: state.live,
    conversations: state.conversations,
    agents: state.agents,
    tasks: state.scheduledTasks,
    codeTasks: state.codeTasks.map((task) => ({ task, activity: activityOf(task, state.taskStatus) })),
    approveInline: approveFromActivity.get(),
    approveOutside: approveOutsideRuns.get(),
    // Runs started outside the window (R6.25), unless the person hid them.
    liveRuns: showOutsideRuns.get() ? state.liveRuns : [],
  };
}

/** The badge's number, for the sidebar. */
export function needsYouNow(): number {
  return needsYouCount(activityInput());
}

/** Reads the scheduled tasks again into the state (Hoje, when the assistant scheduled one). */
export async function loadScheduled() {
  state.scheduledTasks = await api.tasks().catch(() => state.scheduledTasks);
  changed();
}

/**
 * Puts the scheduled tasks in the state and keeps them current: when a run pauses, resumes or
 * ends (`chat://scheduled-runs`), and when a turn of a scheduled run's chat starts or ends.
 */
export function watchActivity() {
  void loadScheduled();
  void listen('chat://scheduled-runs', () => void loadScheduled());
  void listen<{ type: string; conversationId: string }>('chat://event', (event) => {
    if (event.type !== 'started' && event.type !== 'done' && event.type !== 'error') return;
    const chat = state.conversations.find((c) => c.id === event.conversationId);
    // A run of a task the window has not seen yet starts in a chat it does not know either.
    if (!chat || chat.taskId) void loadScheduled();
  });
}

export const SOURCE: Record<RowSource, { label: string; icon: string }> = {
  chat: { label: 'Chat', icon: 'chat' },
  agent: { label: 'Agent run', icon: 'user' },
  // A routine's run, on its schedule or from "Run now": both are the routine's.
  scheduled: { label: 'Routine run', icon: 'clock' },
  code: { label: 'Code task', icon: 'code' },
  terminal: { label: 'In the terminal', icon: 'terminal' },
  external: { label: 'Another tool', icon: 'plug' },
};

/** What an outside run's row says beside its state (R6.25). */
export const NOTE: Record<RowNote, string> = {
  noSignal: 'No update for 20 seconds',
  stopped: 'Stopped',
  interrupted: 'Interrupted: its process ended before it finished',
};

/** Where a run runs, in words; the agent's page says it the same way (R6.20). */
export const PLACE: Record<RowPlace, string> = {
  computer: 'On this computer',
  machine: 'On the agent’s machine',
  worktree: 'In a code task folder',
};

export const STATUS: Record<RowKind, string> = {
  approval: 'Waiting for your approval',
  paused: 'Paused: waiting for your approval',
  choice: 'Waiting for your answer',
  question: 'Waiting for your answer',
  limit: 'Turn limit reached',
  unverified: 'Needs you',
  failed: 'The last run failed',
  review: 'Ready for your review',
  running: 'Working',
  queued: 'Queued',
  finished: 'Finished',
};

/** A model's readable name, else the last part of its reference. */
export function modelName(ref: string): string {
  const model = state.models.find((m) => m.reference === ref);
  return model ? readableName(model) : (ref.split('/').pop() ?? ref);
}

/** Opens what a row is about: its chat (where the card or the review is), or the scheduled tasks for a run that had none. */
export function openRow(row: ActivityRow) {
  if (row.action === 'choose') return choose(row);
  // An ended reply of this app is in its chat, unless the chat was deleted; a run from outside has a page of its own.
  const id = row.conversationId;
  const inChat = id && (state.conversations.some((c) => c.id === id) || state.codeTasks.some((t) => t.conversations.includes(id)));
  if (row.runId && !inChat) navigate({ kind: 'run', id: row.runId });
  else if (row.conversationId) navigate({ kind: 'chat', id: row.conversationId });
  else if (row.taskId) navigate({ kind: 'page', page: 'scheduled' });
}

/** Opens the routine: saving it is the answer. */
function choose(row: ActivityRow) {
  const task = state.scheduledTasks.find((t) => t.id === row.taskId);
  if (!task) return;
  void editTask(task, (tasks) => {
    state.scheduledTasks = tasks;
    changed();
  });
}

/** Open only the report bound to this row's durable routine invocation. */
async function openReport(row: ActivityRow): Promise<void> {
  if (row.routineRunId && row.taskId && row.agentId && row.conversationId) return openRecordedReport({ agent: row.agentId, task: row.taskId, chat: row.conversationId, run: row.routineRunId });
  // A run from before runs were recorded: the row still opens its chat.
  toast(MISSING_RESULT, 'error');
}

async function approve(row: ActivityRow, button: HTMLButtonElement) {
  if (!row.requestId) return;
  button.disabled = true;
  try {
    // The person pressed Approve on this very request, so it is answered for its own chat.
    await api.respondApproval(row.requestId, row.conversationId, true);
  } catch {
    // Already shown; the request still waits.
    button.disabled = false;
    return;
  }
  state.approvals = state.approvals.filter((a) => a.request_id !== row.requestId);
  changed();
}

export function actionButton(row: ActivityRow, beforeActivate?: () => void): HTMLElement {
  const id = row.conversationId;
  const resume = row.kind === 'limit' && id && state.codeTasks.find((t) => t.id === row.codeTaskId)?.lastRun?.limit !== 'monthly';
  const run = (e: MouseEvent) => {
    e.stopPropagation();
    // A containing page can save its return target before this action navigates.
    beforeActivate?.();
    if (resume && id) return void continueStopped(id, e.currentTarget as HTMLButtonElement);
    if (row.action === 'approve') void approve(row, e.currentTarget as HTMLButtonElement);
    else if (row.action === 'report') void openReport(row);
    else if (row.action === 'choose') choose(row);
    else if (row.action === 'pr' && row.prUrl) window.open(row.prUrl, '_blank', 'noopener');
    else openRow(row);
  };
  const label = resume ? 'Continue' : { approve: 'Approve', review: 'Review', choose: 'Choose', open: 'Open', report: 'Report', pr: 'Pull request' }[row.action];
  const primary = row.kind === 'limit' || row.action === 'approve' || row.action === 'review' || row.action === 'choose';
  return h('button', { class: `btn btn-sm ${primary ? 'btn-primary' : 'btn-secondary'}`, on: { click: run } }, label);
}
