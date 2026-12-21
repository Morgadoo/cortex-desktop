/** Shared Activity data and actions for the sidebar, Today and the Activity page. */
import { api } from '../core/api';
import { call } from '../core/call';
import type { GalleryItem } from '../core/generated/ipc';
import { changed, navigate, state } from '../core/state';
import { approveFromActivity, approveOutsideRuns, showOutsideRuns } from '../core/prefs';
import { readableName } from '../core/model-list';
import { libraryView } from '../core/library';
import { wantOrigin } from '../canvas/gallery-model';
import { openArtifact } from '../canvas/artifact-panel';
import { activityOf } from '../chat/code-status';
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
  if (row.runId) navigate({ kind: 'run', id: row.runId });
  else if (row.conversationId) navigate({ kind: 'chat', id: row.conversationId });
  else if (row.taskId) navigate({ kind: 'page', page: 'scheduled' });
}

/**
 * The run's report (R6.8): the newest document of that agent's run of that task, opened beside
 * the run's chat (the side panel lives in a chat); none found, the agent's results in the gallery.
 */
async function openReport(row: ActivityRow) {
  const items = await call<GalleryItem[]>('chat_gallery').catch(() => [] as GalleryItem[]);
  const report = items.filter((i) => i.agentRun && i.agentRun.taskId === row.taskId && i.agentRun.agentId === row.agentId && i.artifactType === 'document').sort((a, b) => b.modified.localeCompare(a.modified))[0];
  if (report && row.conversationId) {
    navigate({ kind: 'chat', id: row.conversationId });
    // The chat view attaches its panel when it is drawn, on the next frame.
    requestAnimationFrame(() => requestAnimationFrame(() => void openArtifact(report.id)));
    return;
  }
  wantOrigin(`agent:${row.agentId ?? ''}`);
  navigate(libraryView('artifacts'));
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

export function actionButton(row: ActivityRow): HTMLElement {
  const run = (e: MouseEvent) => {
    e.stopPropagation();
    if (row.action === 'approve') void approve(row, e.currentTarget as HTMLButtonElement);
    else if (row.action === 'report') void openReport(row);
    else if (row.action === 'pr' && row.prUrl) window.open(row.prUrl, '_blank', 'noopener');
    else openRow(row);
  };
  const label = { approve: 'Approve', review: 'Review', open: 'Open', report: 'Report', pr: 'Pull request' }[row.action];
  const primary = row.action === 'approve' || row.action === 'review';
  return h('button', { class: `btn btn-sm ${primary ? 'btn-primary' : 'btn-secondary'}`, on: { click: run } }, label);
}
