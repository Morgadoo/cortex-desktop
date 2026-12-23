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
import { readableName } from '../core/model-list';
import { state } from '../core/state';
import { daysAgo, timeLabel } from '../core/clock';
import { plural } from '../core/plural';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { foldAttempts, type WorkRow } from './activity-attempts';
import { activityList, problemText, ROW_STATE, type ActivityRow } from './activity-model';
import { needsYouTitle, WORK_LABEL, WORK_MEANING } from '../core/work-state';
import { activity, indicatorStyle } from '../ui/activity';
import { actionButton, activityInput, loadScheduled, NOTE, openRow, PLACE, SOURCE, STATUS } from './activity';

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
  const title = row.kind === 'limit' && row.detail ? row.detail : row.note ? NOTE[row.note] : STATUS[row.kind];
  const work = ROW_STATE[row.kind];
  return statusChip(work, title, WORK_LABEL[work]);
}

function describeRows(now: Date) {
  const agents = new Map(state.agents.map((a) => [a.id, a]));
  const chats = new Map(state.conversations.map((c) => [c.id, c]));
  const models = new Map(state.models.map((m) => [m.reference, m]));
  const language = interfaceLanguage();
  return (row: WorkRow) => {
    const agent = row.agentId ? agents.get(row.agentId) : undefined;
    const confidential = Boolean(row.title === null && row.conversationId && chats.get(row.conversationId)?.confidential);
    const model = row.model && models.get(row.model);
    const name = model ? readableName(model) : row.model?.split('/').pop();
    const date = row.kind === 'finished' ? daysAgo(row.at, now) : row.kind === 'queued' && row.source === 'scheduled' ? nextRunLabel(row.at, now) : null;
    const { problem, earlier = [], ...values } = row;
    return {
      key: row.key,
      fields: [
        ...Object.values(values),
        problem && problemText(problem),
        earlier.map((r) => `${r.key} ${r.kind} ${r.note} ${endedAt(r, now)}`).join('\n'),
        language,
        agent?.name,
        agent && agentMark(agent),
        confidential,
        // Whether the button says Continue: a monthly limit cannot be continued from here.
        row.kind === 'limit' && state.codeTasks.find((t) => t.id === row.codeTaskId)?.lastRun?.limit,
        name,
        date,
        row.kind === 'running' && indicatorStyle(),
        row.kind === 'running' && elapsed(row.at, now.getTime()),
      ],
      render: () => rowEl(row, agent, confidential, name, date),
    };
  };
}

/** When a row ended: "Today 15:40". */
const endedAt = (row: ActivityRow, now: Date) => `${daysAgo(row.at, now)} ${timeLabel(row.at)}`;

/** Rows whose earlier replies are open, so a redraw leaves them open. */
const openEarlier = new Set<string>();

/** The earlier replies of the same task or chat, folded: how each ended and when; pressing one opens it. */
function earlierReplies(row: WorkRow): HTMLElement | null {
  const rows = row.earlier;
  if (!rows?.length) return null;
  const now = new Date();
  const fold = h(
    'details',
    // The row around it opens the task: a press in here does not.
    { class: 'activity-earlier', open: openEarlier.has(row.key), on: { click: (e: Event) => e.stopPropagation() } },
    h('summary', {}, h('span', {}, plural(rows.length, { one: '{0} earlier reply', other: '{0} earlier replies' }))),
    rows.map((r) => h('button', { type: 'button', class: 'activity-earlier-row', on: { click: () => openRow(r) } }, stateBadge(r), h('span', {}, h('span', {}, daysAgo(r.at, now)), ' ', h('span', {}, timeLabel(r.at)))))
  );
  fold.addEventListener('toggle', () => (fold.open ? openEarlier.add(row.key) : openEarlier.delete(row.key)));
  return fold;
}

function rowEl(row: WorkRow, agent: (typeof state.agents)[number] | undefined, confidential: boolean, name: string | undefined, date: string | null): HTMLElement {
  const source = SOURCE[row.source];
  const title = row.title ?? (confidential ? 'A confidential chat' : 'Untitled chat');
  const upcoming = row.kind === 'queued' && row.source === 'scheduled';
  const status = upcoming
    ? h('span', {}, date)
    : row.note
      ? h('span', { class: `activity-note ${row.note}` }, NOTE[row.note])
      : row.kind === 'running'
        ? h('span', { class: 'ld-line' }, activity('task', 12), h('span', { class: 'activity-elapsed', 'data-started': String(row.at) }, elapsed(row.at)))
        : row.kind === 'finished' && !row.problem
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
      ),
      earlierReplies(row)
    ),
    actionButton(row)
  );
}

function group(heading: HTMLElement, meaning: string | ((count: number) => string), empty?: string) {
  const title = h('h2', { class: 'activity-heading' }, heading);
  const count = h('span', { class: 'activity-count' });
  const list = h('div', { class: 'activity-rows' });
  const placeholder = empty ? h('p', { class: 'muted activity-empty' }, empty) : null;
  const el = h('section', { class: 'activity-group' }, title, list);
  const cache = new KeyedRows();
  return {
    el,
    update(rows: WorkRow[], describe: ReturnType<typeof describeRows>) {
      cache.update(list, rows, describe);
      // "Needs you" says how many, so its meaning follows the rows.
      const said = typeof meaning === 'function' ? meaning(rows.length) : meaning;
      if (said) title.title = count.title = said;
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
    const input = activityInput();
    const groups = foldAttempts(activityList(input, now.getTime()), input);
    const done = this.more ? [...groups.done, ...groups.older] : groups.done;
    this.ticking(groups.working.length > 0);
    const active = document.activeElement;
    const focused = active?.closest<HTMLElement>('.activity-row');
    const key = focused && this.body.contains(focused) ? focused.dataset.activity : null;
    const place = active?.closest('.activity-earlier') ? '.activity-earlier summary' : ':scope > button';
    const board = this.body.dataset.layout === 'board';
    if (!this.sections.length || board !== this.board) {
      this.board = board;
      const labels = { needsYou: 'Waiting for you', working: 'Running', scheduled: 'Scheduled', done: 'Done', interrupted: WORK_LABEL.interrupted };
      this.sections = board
        ? columns.map((column) => group(statusChip(column, undefined, labels[column]), labels[column]))
        : [
            group(h('span', {}, WORK_LABEL.needsYou), needsYouTitle, 'Nothing needs you right now.'),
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
      (active === focused ? row : row?.querySelector<HTMLElement>(place))?.focus({ preventScroll: true });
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
