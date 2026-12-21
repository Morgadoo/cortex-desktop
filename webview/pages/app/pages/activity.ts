/**
 * The Activity page (R6.18): one calm list of what needs the person, what is working, what waits
 * for review and what ended, each row with its state in the shared vocabulary (`core/work-state.ts`), across agent runs, scheduled runs and code tasks (`activity-model.ts` decides which row
 * goes where). It redraws on the state's changes, which the existing events drive; the scheduled
 * tasks join the state here (`watchActivity`). A 30-second tick only rewrites elapsed times.
 */
import { viewSwitch } from '../ui/view-switch';
import { boardRows, columns } from './activity-board';
import { nextRunLabel } from '../core/clock';
import { statusChip } from '../ui/status';
import { agentMark, avatar } from '../ui/agent-avatar';
import { KeyedRows } from '../ui/keyed-rows';
import { interfaceLanguage } from '../core/i18n';
import { api } from '../core/api';
import { call } from '../core/call';
import type { GalleryItem } from '../core/generated/ipc';
import { changed, navigate, state } from '../core/state';
import { approveFromActivity, approveOutsideRuns, showOutsideRuns } from '../core/prefs';
import { daysAgo, timeLabel } from '../core/clock';
import { plural } from '../core/plural';
import { readableName } from '../core/model-list';
import { libraryView } from '../core/library';
import { wantOrigin } from '../canvas/gallery-model';
import { openArtifact } from '../canvas/artifact-panel';
import { activityOf } from '../chat/code-status';
import { listen } from '../../../shared/tauri';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { activityList, needsYouCount, problemText, ROW_STATE, type ActivityInput, type ActivityRow, type RowKind, type RowNote, type RowPlace, type RowSource } from './activity-model';
import { WORK_LABEL, WORK_MEANING } from '../core/work-state';
import { activity, indicatorStyle } from '../ui/activity';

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

/** How long a row has worked, in whole minutes or hours. */
function elapsed(at: number, now = Date.now()): string {
  if (!at) return 'Working';
  const minutes = Math.floor((now - at) / 60_000);
  if (minutes < 1) return 'Just started';
  if (minutes < 60) return plural(minutes, { one: 'Working for {0} minute', other: 'Working for {0} minutes' });
  return plural(Math.floor(minutes / 60), { one: 'Working for {0} hour', other: 'Working for {0} hours' });
}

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

export function stateBadge(row: ActivityRow): HTMLElement {
  if (row.kind === 'queued' && row.source === 'scheduled') return statusChip('scheduled');
  return statusChip(ROW_STATE[row.kind], STATUS[row.kind]);
}

function describeRows(now: Date) {
  const agents = new Map(state.agents.map((a) => [a.id, a]));
  const chats = new Map(state.conversations.map((c) => [c.id, c]));
  const models = new Map(state.models.map((m) => [m.reference, m]));
  const language = interfaceLanguage();
  return (row: ActivityRow) => {
    const agent = row.agentId ? agents.get(row.agentId) : undefined;
    const confidential = Boolean(row.title === null && row.conversationId && chats.get(row.conversationId)?.confidential);
    const model = row.model && models.get(row.model);
    const name = model ? readableName(model) : row.model?.split('/').pop();
    const date = row.kind === 'finished' ? daysAgo(row.at, now) : row.kind === 'queued' && row.source === 'scheduled' ? nextRunLabel(row.at, now) : null;
    const { problem, ...values } = row;
    return {
      key: row.key,
      fields: [
        ...Object.values(values),
        problem && problemText(problem),
        language,
        agent?.name,
        agent && agentMark(agent),
        confidential,
        name,
        date,
        row.kind === 'running' && indicatorStyle(),
        row.kind === 'running' && elapsed(row.at, now.getTime()),
      ],
      render: () => rowEl(row, agent, confidential, name, date),
    };
  };
}

function rowEl(row: ActivityRow, agent: (typeof state.agents)[number] | undefined, confidential: boolean, name: string | undefined, date: string | null): HTMLElement {
  const source = SOURCE[row.source];
  const title = row.title ?? (confidential ? 'A confidential chat' : 'Untitled chat');
  const upcoming = row.kind === 'queued' && row.source === 'scheduled';
  const status = upcoming
    ? h('span', {}, date)
    : row.note
      ? h('span', { class: `activity-note ${row.note}` }, NOTE[row.note])
      : row.kind === 'running'
        ? h('span', { class: 'ld-line' }, activity('task', 12), h('span', { class: 'activity-elapsed', 'data-started': String(row.at) }, elapsed(row.at)))
        : row.kind === 'finished'
          ? h('span', {}, h('span', {}, date), ' ', h('span', {}, timeLabel(row.at)))
          : row.problem
            ? h('span', { class: 'activity-problem' }, problemText(row.problem))
            : null;
  return h(
    'div',
    { class: `activity-row ${row.kind}`, 'data-activity': row.key, role: 'button', tabindex: 0, on: { click: () => openRow(row), keydown: (e: KeyboardEvent) => e.target === e.currentTarget && e.key === 'Enter' && openRow(row) } },
    agent ? avatar(agent) : h('span', { class: 'activity-icon', title: source.label }, icon(source.icon, 16)),
    h(
      'div',
      { class: 'activity-text' },
      h('div', { class: 'activity-title' }, h('strong', { class: row.title ? 'no-translate' : '', title }, title), stateBadge(row)),
      h('div', { class: 'activity-detail' }, row.detail ? h('span', {}, row.detail) : confidential && row.kind === 'approval' ? h('span', {}, 'Needs your approval') : status),
      h(
        'div',
        { class: 'activity-meta muted' },
        h('span', { class: 'activity-source' }, source.label),
        upcoming ? null : h('span', {}, PLACE[row.place]),
        row.model ? h('span', { class: 'no-translate' }, name) : null,
        row.detail ? status : null
      )
    ),
    actionButton(row)
  );
}

function group(heading: HTMLElement, meaning?: string, empty?: string) {
  const title = h('h2', { class: 'activity-heading', title: meaning }, heading);
  const count = h('span', { class: 'activity-count' });
  const list = h('div', { class: 'activity-rows' });
  const placeholder = empty ? h('p', { class: 'muted activity-empty' }, empty) : null;
  const el = h('section', { class: 'activity-group' }, title, list);
  const cache = new KeyedRows();
  return {
    el,
    update(rows: ActivityRow[], describe: ReturnType<typeof describeRows>) {
      cache.update(list, rows, describe);
      if (!rows.length && placeholder) {
        count.remove();
        list.replaceWith(placeholder);
      } else {
        placeholder?.replaceWith(list);
        if (!count.parentNode) title.append(count);
        if (count.textContent !== String(rows.length)) count.textContent = String(rows.length);
      }
    },
  };
}

export class ActivityPage {
  readonly el = h('div', { class: 'page activity-page' });
  readonly key = 'page:activity';
  private body = h('div', { class: 'activity-groups' });
  private more = false;
  private showMore = h('button', { class: 'btn btn-link btn-sm', on: { click: () => ((this.more = true), this.update()) } }, 'Show more');
  private sections: ReturnType<typeof group>[] = [];
  private board = false;
  private tick: number | null = null;

  constructor() {
    this.el.append(
      h(
        'header',
        { class: 'page-header' },
        h('h1', { title: 'What needs you, what is working, what to review and what ended, across your agents, routines and code tasks.' }, 'Activity'),
        viewSwitch('cortex.activity.view', ['list', 'cards', 'board'], this.body, () => this.update())
      ),
      this.body
    );
    void loadScheduled();
    this.update();
  }

  update() {
    const now = new Date();
    const groups = activityList(activityInput(), now.getTime());
    const done = this.more ? [...groups.done, ...groups.older] : groups.done;
    this.ticking(groups.working.length > 0);
    const active = document.activeElement;
    const focused = active?.closest<HTMLElement>('.activity-row');
    const key = focused && this.body.contains(focused) ? focused.dataset.activity : null;
    const board = this.body.dataset.layout === 'board';
    if (!this.sections.length || board !== this.board) {
      this.board = board;
      const labels = { needsYou: 'Waiting for you', working: 'Running', scheduled: 'Scheduled', done: 'Done', interrupted: 'Failed' };
      this.sections = board
        ? columns.map((column) => group(statusChip(column, undefined, labels[column])))
        : [
            group(h('span', {}, WORK_LABEL.needsYou), WORK_MEANING.needsYou, 'Nothing needs you right now.'),
            group(h('span', {}, WORK_LABEL.working), 'Working now, and queued to start.', 'Nothing is running.'),
            group(h('span', {}, WORK_LABEL.toReview), WORK_MEANING.toReview, 'Nothing to review.'),
            group(h('span', {}, 'Ended'), 'Completed or interrupted in the last 7 days.', 'Nothing finished in the last 7 days.'),
          ];
      clear(
        this.body,
        this.sections.map((section) => section.el)
      );
    }
    const describe = describeRows(now);
    const data = board ? boardRows([...groups.needsYou, ...groups.working, ...groups.toReview, ...done], state.scheduledTasks, now.getTime()) : null;
    const rows = data ? columns.map((column) => data[column]) : [groups.needsYou, groups.working, groups.toReview, done];
    this.sections.forEach((section, i) => section.update(rows[i]!, describe));
    const footer = board ? this.body : this.sections[this.sections.length - 1]!.el;
    if (this.more || !groups.older.length) this.showMore.remove();
    else if (this.showMore.parentNode !== footer) footer.append(this.showMore);
    if (key && !active?.isConnected && !this.body.contains(document.activeElement)) {
      const row = this.body.querySelector<HTMLElement>(`[data-activity="${CSS.escape(key)}"]`);
      (active === focused ? row : row?.querySelector('button'))?.focus({ preventScroll: true });
    }
  }

  /** Rewrites the elapsed times every 30 seconds while something works; reads no data. */
  private ticking(on: boolean) {
    if (on && this.tick === null) {
      this.tick = window.setInterval(() => {
        for (const el of this.el.querySelectorAll<HTMLElement>('.activity-elapsed')) el.textContent = elapsed(Number(el.dataset.started));
      }, 30_000);
    } else if (!on && this.tick !== null) {
      window.clearInterval(this.tick);
      this.tick = null;
    }
  }

  dispose() {
    this.ticking(false);
  }
}
