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
import { avatar } from '../ui/agent-avatar';
import { state } from '../core/state';
import { daysAgo, timeLabel } from '../core/clock';
import { plural } from '../core/plural';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { activityList, problemText, ROW_STATE, type ActivityRow } from './activity-model';
import { WORK_LABEL, WORK_MEANING } from '../core/work-state';
import { activity } from '../ui/activity';
import { actionButton, activityInput, loadScheduled, modelName, NOTE, openRow, PLACE, SOURCE, STATUS } from './activity';

/** How long a row has worked, in whole minutes or hours. */
function elapsed(at: number, now = Date.now()): string {
  if (!at) return 'Working';
  const minutes = Math.floor((now - at) / 60_000);
  if (minutes < 1) return 'Just started';
  if (minutes < 60) return plural(minutes, { one: 'Working for {0} minute', other: 'Working for {0} minutes' });
  return plural(Math.floor(minutes / 60), { one: 'Working for {0} hour', other: 'Working for {0} hours' });
}

export function stateBadge(row: ActivityRow): HTMLElement {
  if (row.kind === 'queued' && row.source === 'scheduled') return statusChip('scheduled');
  return statusChip(ROW_STATE[row.kind], STATUS[row.kind]);
}

function rowEl(row: ActivityRow): HTMLElement {
  const source = SOURCE[row.source];
  const agent = state.agents.find((a) => a.id === row.agentId);
  const confidential = row.title === null && row.conversationId !== null && state.conversations.find((c) => c.id === row.conversationId)?.confidential;
  const title = row.title ?? (confidential ? 'A confidential chat' : 'Untitled chat');
  const upcoming = row.kind === 'queued' && row.source === 'scheduled';
  const status = upcoming
    ? h('span', {}, nextRunLabel(row.at))
    : row.note
      ? h('span', { class: `activity-note ${row.note}` }, NOTE[row.note])
      : row.kind === 'running'
        ? h('span', { class: 'ld-line' }, activity('task', 12), h('span', { class: 'activity-elapsed', 'data-started': String(row.at) }, elapsed(row.at)))
        : row.kind === 'finished'
          ? h('span', {}, h('span', {}, daysAgo(row.at)), ' ', h('span', {}, timeLabel(row.at)))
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
        row.model ? h('span', { class: 'no-translate' }, modelName(row.model)) : null,
        row.detail ? status : null
      )
    ),
    actionButton(row)
  );
}

function group(heading: string, meaning: string, empty: string, rows: ActivityRow[], extra?: HTMLElement | null): HTMLElement {
  return h(
    'section',
    { class: 'activity-group' },
    h('h2', { class: 'activity-heading', title: meaning }, h('span', {}, heading), rows.length ? h('span', { class: 'activity-count' }, String(rows.length)) : null),
    rows.length ? h('div', { class: 'activity-rows' }, rows.map(rowEl)) : h('p', { class: 'muted activity-empty' }, empty),
    extra ?? null
  );
}

export class ActivityPage {
  readonly el = h('div', { class: 'page activity-page' });
  readonly key = 'page:activity';
  private body = h('div', { class: 'activity-groups' });
  private more = false;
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
    const groups = activityList(activityInput(), Date.now());
    const done = this.more ? [...groups.done, ...groups.older] : groups.done;
    const more = !this.more && groups.older.length ? h('button', { class: 'btn btn-link btn-sm', on: { click: () => ((this.more = true), this.update()) } }, 'Show more') : null;
    this.ticking(groups.working.length > 0);
    if (this.body.dataset.layout === 'board') {
      const board = boardRows([...groups.needsYou, ...groups.working, ...groups.toReview, ...done], state.scheduledTasks, Date.now());
      const labels = { needsYou: 'Waiting for you', working: 'Running', scheduled: 'Scheduled', done: 'Done', interrupted: 'Failed' };
      clear(
        this.body,
        columns.map((key) =>
          h(
            'section',
            { class: 'activity-group' },
            h('h2', { class: 'activity-heading' }, statusChip(key, undefined, labels[key]), h('span', { class: 'activity-count' }, String(board[key].length))),
            h('div', { class: 'activity-rows' }, board[key].map(rowEl))
          )
        )
      );
      if (more) this.body.append(more);
      return;
    }
    clear(
      this.body,
      group(WORK_LABEL.needsYou, WORK_MEANING.needsYou, 'Nothing needs you right now.', groups.needsYou),
      group(WORK_LABEL.working, 'Working now, and queued to start.', 'Nothing is running.', groups.working),
      group(WORK_LABEL.toReview, WORK_MEANING.toReview, 'Nothing to review.', groups.toReview),
      group('Ended', 'Completed or interrupted in the last 7 days.', 'Nothing finished in the last 7 days.', done, more)
    );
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
