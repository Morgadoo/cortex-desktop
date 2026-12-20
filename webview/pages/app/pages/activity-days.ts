/** Personal activity by date, shared by Hoje and the project summary. */
import { avatar } from '../ui/agent-avatar';
import { api } from '../core/api';
import type { ActivityMonth, DayCounts, DayItem, DayKind } from '../core/generated/ipc';
import { interfaceLanguage, translate } from '../core/i18n';
import { dateLabel, timeLabel } from '../core/clock';
import { plural } from '../core/plural';
import { openProjectTask } from '../core/project-page';
import { navigate, state } from '../core/state';
import { localDay } from '../core/tasks';
import { openArtifact } from '../canvas/artifact-panel';
import { clear, h } from '../ui/h';
import { icon } from '../ui/icons';
import { toast } from '../ui/overlay';
import { civil, intensity, MonthReader, moveDay, total, weekStart } from './activity-days-model';

const label = (text: string) => translate(text) ?? text;
const symbols: Record<DayKind, string> = { chat: 'chat', task: 'checklist', code: 'code', merge: 'branch', run: 'sparkle' };
const kinds: Record<DayKind, string> = { chat: 'Chat', task: 'Task', code: 'Code task', merge: 'Code merge', run: 'Agent run' };
const link = (text: string, click: () => void, disabled = false) => h('button', { class: 'btn btn-link btn-sm', disabled, on: { click } }, text);
const empty = { chats: 0, tasks: 0, merges: 0, runs: 0 };
const counts = (c: DayCounts = empty) =>
  [plural(c.chats, { one: '{0} chat', other: '{0} chats' }), plural(c.tasks, { one: '{0} task', other: '{0} tasks' }), plural(c.merges, { one: '{0} merge', other: '{0} merges' }), plural(c.runs, { one: '{0} run', other: '{0} runs' })]
    .map(label)
    .join(' · ');

export class ActivityDays {
  readonly el = h('section', { class: 'today-section activity-days', 'data-section': 'days' });
  private body = h('div', { 'aria-live': 'polite' });
  private reader = new MonthReader(api.activityMonth);
  private locale = interfaceLanguage() === 'pt' ? 'pt-PT' : interfaceLanguage();
  private full = new Intl.DateTimeFormat(this.locale, { dateStyle: 'full' });
  private cursor = '';
  private offset = 0;
  private stamp = '';

  constructor(private project: string | null) {
    this.el.append(h('div', { class: 'today-heading' }, h('h2', {}, 'Activity by day')), this.body);
    const view = state.view;
    const day = view.kind === 'home' || view.kind === 'project' ? view.activityDay : undefined;
    this.stamp = this.signature();
    void this.load(day ?? null, Boolean(day));
  }

  private signature() {
    return JSON.stringify([
      localDay(new Date()),
      new Date().getTimezoneOffset(),
      [...state.tasks],
      state.projects.map((p) => [p.id, p.name]),
      state.conversations.map((c) => [c.id, c.projectId, c.confidential, c.title, c.updatedAt]),
      state.codeTasks.map((t) => [t.id, t.updatedAt]),
    ]);
  }

  update() {
    const stamp = this.signature();
    if (this.stamp === stamp) return;
    this.stamp = stamp;
    const data = this.reader.data;
    void this.load(data && data.day !== data.today ? data.day : null, this.el.contains(document.activeElement));
  }

  dispose() {
    this.reader.cancel();
  }

  private async load(day: string | null, focus: boolean, offset = 0, check?: DayItem) {
    const pending = this.reader.load(day, this.project, offset, true);
    if (!check) clear(this.body, h('p', { class: 'muted' }, 'Loading…'));
    if (!(await pending)) return;
    const data = this.reader.data;
    if (this.reader.status === 'error' || !data) {
      const retry = link('Retry', () => void this.load(day, true, offset));
      clear(this.body, h('p', {}, 'Activity history unavailable'), retry);
      if (focus) retry.focus();
      return;
    }
    if (check) {
      if (!this.el.isConnected) return;
      const found = data.items.find((i) => i.kind === check.kind && i.id === check.id && i.project === check.project);
      if (found) return this.open(found, data.day);
      toast('This item is no longer available. Activity has been refreshed.');
      if (offset) return void this.load(data.day, true);
    }
    this.offset = offset;
    this.cursor = data.day;
    this.draw(data);
    if (focus) requestAnimationFrame(() => this.el.querySelector<HTMLElement>('.day-cell[tabindex="0"]')?.focus());
  }

  private draw(data: ActivityMonth) {
    clear(this.body);
    if (data.incomplete) this.body.append(h('p', { role: 'status' }, 'Some activity could not be recorded.'));
    if (!data.since) {
      this.body.append(
        h('p', { class: 'muted' }, 'Your activity will appear here when you send a message.'),
        link('New chat', () => navigate({ kind: 'home', projectId: this.project }))
      );
      return;
    }
    const since = data.since;
    const date = civil(this.cursor);
    const first = new Date(date.getFullYear(), date.getMonth(), 1, 12);
    const last = new Date(date.getFullYear(), date.getMonth() + 1, 0, 12);
    const start = weekStart(this.locale);
    const grid = h('div', { class: 'day-grid' });
    const month = h('strong', {}, date.toLocaleDateString(this.locale, { month: 'long', year: 'numeric' }));
    const today = () => void this.load(null, true);
    const controls = h(
      'div',
      { class: 'day-controls' },
      month,
      link('Previous month', () => this.move('PageUp', data, true), localDay(first) <= since),
      link('Today', today),
      link('Next month', () => this.move('PageDown', data, true), localDay(last) >= data.today)
    );
    const hint = h('div', { class: 'day-hint' });
    const details = this.details(data, today);
    for (let i = 0; i < 7; i++) grid.append(h('span', { class: 'day-weekday', 'aria-hidden': 'true' }, new Date(2023, 0, 1 + start + i).toLocaleDateString(this.locale, { weekday: 'short' })));
    for (let i = 1; i <= last.getDate(); i++) {
      const at = new Date(date.getFullYear(), date.getMonth(), i, 12);
      const key = localDay(at);
      const n = total(data.days[key]);
      const description = [this.full.format(at), label(plural(n, { one: '{0} item', other: '{0} items' }))].join(' · ');
      const cell = h(
        'button',
        {
          class: 'day-cell',
          'data-day': key,
          'data-level': intensity(n),
          'aria-label': description,
          'aria-current': key === data.today ? 'date' : null,
          'aria-pressed': String(key === data.day),
          disabled: key < since || key > data.today,
          tabindex: key === this.cursor ? '0' : '-1',
          on: {
            click: () => void this.load(key, true),
            focus: () => {
              hint.textContent = description;
            },
            keydown: (e) => {
              if (this.move(e.key, data, false)) e.preventDefault();
            },
          },
        },
        h('span', { class: 'day-number' }, i.toLocaleString(this.locale))
      );
      if (i === 1) cell.style.setProperty('--first-day', String(((first.getDay() - start + 7) % 7) + 1));
      grid.append(cell);
    }
    this.body.append(controls, h('div', { class: 'day-layout' }, grid, hint, details), h('p', { class: 'today-quiet' }, 'Recorded in local time', ` · ${dateLabel(since, this.locale)} – ${dateLabel(data.today, this.locale)}`));
  }

  private move(key: string, data: ActivityMonth, select: boolean) {
    const next = moveDay(this.cursor, key, data.since!, data.today, getComputedStyle(this.el).direction === 'rtl');
    if (!next) return false;
    if (select) void this.load(next, true);
    else {
      this.cursor = next;
      if (!this.el.querySelector(`[data-day="${next}"]`)) {
        void this.load(next, true);
        return true;
      }
      const old = this.el.querySelector<HTMLElement>('.day-cell[tabindex="0"]');
      if (old) old.tabIndex = -1;
      const cell = this.el.querySelector<HTMLElement>(`[data-day="${next}"]`)!;
      cell.tabIndex = 0;
      cell.focus();
    }
    return true;
  }

  private details(data: ActivityMonth, today: () => void) {
    const list = h('div', { class: 'day-details' }, h('h3', {}, this.full.format(civil(data.day)), h('span', {}, counts(data.days[data.day]))));
    if (!data.items.length) list.append(h('p', { class: 'muted' }, 'No activity on this day'), link('Today', today));
    for (const item of data.items) {
      const name = state.projects.find((p) => p.id === item.project)?.name;
      const agentId = item.kind === 'run' ? state.conversations.find((c) => c.id === (item.chat ?? item.id))?.agentId : null;
      const agent = agentId ? state.agents.find((a) => a.id === agentId) : null;
      list.append(
        h(
          'button',
          { class: 'day-result', 'data-kind': item.kind, on: { click: () => void this.load(data.day, true, this.offset, item) } },
          h('span', { title: kinds[item.kind], 'aria-label': kinds[item.kind], role: 'img' }, agent ? avatar(agent) : icon(symbols[item.kind], 16)),
          h('strong', { class: 'no-translate', title: item.title }, item.title || label('Untitled chat')),
          name ? h('span', { class: 'badge no-translate', title: name }, name) : null,
          h('time', { class: 'muted' }, timeLabel(item.at))
        )
      );
    }
    if (this.offset) list.append(link('Previous', () => void this.load(data.day, true, Math.max(0, this.offset - 25))));
    if (data.more) list.append(link('Next', () => void this.load(data.day, true, this.offset + data.items.length)));
    return list;
  }

  private open(item: DayItem, day: string) {
    const view = state.view;
    if (view.kind !== 'home' && view.kind !== 'project') return;
    view.activityDay = day;
    if (item.kind === 'task' && item.project) return openProjectTask(item.project, item.id);
    if ((item.kind === 'code' || item.kind === 'merge') && item.repo) return navigate({ kind: 'board', repoId: item.repo, taskId: item.id, reviewMerge: item.kind === 'merge' });
    const id = item.chat ?? item.id;
    navigate({ kind: 'chat', id });
    if (item.report)
      requestAnimationFrame(() =>
        requestAnimationFrame(() => {
          if (state.view.kind === 'chat' && state.view.id === id) void openArtifact(item.report!, { versionIndex: item.version ?? undefined });
        })
      );
  }
}
